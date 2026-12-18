//! Close only a final-cast crack between proven adjacent Source edges. The
//! original receiver plane and every Source XY/alpha fragment remain present.
use super::{Cell, GroundTriangle, Meter, Result, cross};
mod cut_road;
mod collapsed;
pub(super) use collapsed::{repair as repair_collapsed,draped_slivers};
pub(super) use cut_road::{repair as repair_cut_road,retained_edge};

/// A pair of authenticated actual Kerb faces must form the authored quad,
/// including both complete vertical endpoint columns and the real diagonal.
fn quad(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> Option<[[f64; 3]; 4]> {
    let mut points = [[0.; 3]; 4];
    let mut len = 0;
    for p in a.into_iter().chain(b) {
        if points[..len]
            .iter()
            .any(|q| q.map(f64::to_bits) == p.map(f64::to_bits))
        {
            continue;
        }
        if len == 4 {
            return None;
        }
        points[len] = p;
        len += 1;
    }
    if len != 4 {
        return None;
    }
    points.sort_unstable_by(|a, b| {
        a[0].total_cmp(&b[0])
            .then(a[2].total_cmp(&b[2]))
            .then(a[1].total_cmp(&b[1]))
    });
    let [al, ah, bl, bh] = points;
    if [al[0], al[2]] != [ah[0], ah[2]]
        || [bl[0], bl[2]] != [bh[0], bh[2]]
        || [al[0], al[2]] == [bl[0], bl[2]]
        || ah[1] <= al[1]
        || bh[1] <= bl[1]
    {
        return None;
    }
    let mut shared = [[0.; 3]; 2];
    let mut n = 0;
    for p in a {
        if b.contains(&p) {
            if n == 2 {
                return None;
            }
            shared[n] = p;
            n += 1;
        }
    }
    if n != 2 || [shared[0][0], shared[0][2]] == [shared[1][0], shared[1][2]] {
        return None;
    }
    // The shared edge must be a diagonal, never either complete top/base edge.
    if (shared.contains(&al) && shared.contains(&bl))
        || (shared.contains(&ah) && shared.contains(&bh))
    {
        return None;
    }
    Some(points)
}
fn flat(p: [f64; 3]) -> [f64; 3] {
    [p[0], 0., p[2]]
}
#[derive(Clone, Copy)]
struct Edge {
    origin: [f64; 2],
    delta: [f64; 2],
    band: f64,
    bounds: [f64; 4],
}
fn edge(t: &GroundTriangle, e: usize) -> Edge {
    let a = t.points[e];
    let b = t.points[(e + 1) % 3];
    let radius = [a[0], a[2], b[0], b[2]]
        .into_iter()
        .map(|v| super::ulp(v as f32))
        .fold(0., f64::max)
        * 2.;
    let dx = b[0] - a[0];
    let dz = b[2] - a[2];
    Edge {
        origin: [a[0], a[2]], delta: [dx, dz], band: radius * (dx.abs() + dz.abs()),
        bounds: [a[0].min(b[0])-radius,a[2].min(b[2])-radius,a[0].max(b[0])+radius,a[2].max(b[2])+radius],
    }
}
impl Edge {
    fn near(&self, centre:[f64;2])->bool {
        cross(self.delta,[centre[0]-self.origin[0],centre[1]-self.origin[1]]).abs()<=self.band
            && (0..2).all(|k|centre[k]>=self.bounds[k]&&centre[k]<=self.bounds[k+2])
    }
}
#[derive(Clone,Copy)]
struct CastSource<'a>{ground:&'a GroundTriangle,points:[[f64;3];3]}
#[derive(Clone,Copy)]
struct Row {
    key:Option<[u32;2]>,
    fields:std::mem::MaybeUninit<RowFields>,
}
#[derive(Clone,Copy)]
struct RowFields {
    edges:[Option<Edge>;3],
    original:Option<Option<[[f64;3];3]>>,
    proven:Option<Option<[[f64;3];3]>>,
}
impl RowFields {const EMPTY:Self=Self{edges:[None;3],original:None,proven:None};}
impl Row{const EMPTY:Self=Self{key:None,fields:std::mem::MaybeUninit::uninit()};}
struct Absences {
    words:[std::mem::MaybeUninit<u64>;144],
    initialized:[u64;3],
}
impl Absences {fn new()->Self{Self{words:[std::mem::MaybeUninit::uninit();144],initialized:[0;3]}}}
type Partition = (usize,usize,crate::physics_source::Kind);
#[derive(Clone,Copy)]
struct PartitionRow {key:Option<u32>,proof:Option<Partition>}
impl PartitionRow {const EMPTY:Self=Self{key:None,proof:None};}
struct Partitions {index:usize,rows:[PartitionRow;32]}
type NearbyMasks = [Option<([f64;2],u128)>;32];
/// Scoped to ONE immutable local candidate bank. Every row authenticates its
/// original ground order and Source code. Larger streamed banks use the full
/// uncached calculation after these slots; no candidate is omitted.
pub(super) struct Cache {
    lookup_work:u64,
    rows:[Row;32],
    domain:usize,
    no_bands:Option<Absences>,
    partitions:Option<Partitions>,
    nearby:Option<NearbyMasks>,
}
impl Cache {
    pub(super) fn for_uncovered<'a>(current:&[Cell],cache:&'a mut Option<Self>,domain:usize,meter:&mut Meter<'_>)->Result<Option<&'a mut Self>>{
        for cell in current{meter.tick(1)?;if cell.winner.is_none(){if cache.is_none(){*cache=Some(Self::new(domain,meter)?);}return Ok(cache.as_mut());}}
        Ok(None)
    }
    pub(super) fn new(domain:usize,meter:&mut Meter<'_>)->Result<Self>{
        // Only keys are initially meaningful. Each row's other five fields
        // are initialized and paid on first use, inside the same stack bank.
        meter.tick(35)?;
        Ok(Self{lookup_work:9,rows:[Row::EMPTY;32],domain,no_bands:None,partitions:None,nearby:None})
    }
    pub(super) fn for_bore(domain:usize,meter:&mut Meter<'_>)->Result<Self>{let mut out=Self::new(domain,meter)?;meter.tick(1)?;out.lookup_work=64;Ok(out)}
    fn partition(&mut self,index:&super::GroundIndex<'_>,t:&GroundTriangle,meter:&mut Meter<'_>)->Result<Option<Partition>>{
        // Only immutable owner/layer eligibility is shared. Every actual face
        // still authenticates its own nine original XYZ words through Source.
        meter.tick(3)?;
        let Some(key)=index.partition_key(t) else{return Ok(None);};
        let owner=index as *const _ as usize;
        if self.partitions.is_none(){
            meter.tick(1+(std::mem::size_of::<[PartitionRow;32]>()/std::mem::size_of::<usize>()) as u64)?;
            self.partitions=Some(Partitions{index:owner,rows:[PartitionRow::EMPTY;32]});
        }
        let cache=self.partitions.as_mut().ok_or(super::Error::Invalid)?;
        if cache.index!=owner{return Err(super::Error::Foreign);}
        meter.tick(1)?;
        let start=(key.wrapping_mul(0x9e3779b9)>>27) as usize;
        for offset in 0..32 {
            meter.tick(1)?;
            let row=&mut cache.rows[(start+offset)&31];
            if row.key==Some(key){meter.tick(3)?;return Ok(row.proof);}
            if row.key.is_none(){
                meter.tick(28)?;let proof=index.refined_curb_partition(t);
                *row=PartitionRow{key:Some(key),proof};return Ok(proof);
            }
        }
        // The entire uncached tail remains eligible; no layer is truncated.
        meter.tick(28)?;Ok(index.refined_curb_partition(t))
    }
    fn row(&mut self,t:&GroundTriangle,slot:usize,meter:&mut Meter<'_>)->Result<Option<&mut RowFields>>{
        meter.tick(2)?;let key=[t.order,t.source_code];
        if slot>=self.domain{return Err(super::Error::Foreign);}
        let Some(row)=self.rows.get_mut(slot) else{return Ok(None);};
        match row.key{
            None=>{meter.tick(5)?;row.fields.write(RowFields::EMPTY);meter.tick(1)?;row.key=Some(key);}
            Some(old)if old!=key=>return Err(super::Error::Foreign),
            _=>{}
        }
        // SAFETY: a matching key is installed only after its complete fields
        // are written. A cancelled initialization leaves key=None; a foreign
        // key returns above. No unwritten payload is ever inspected.
        Ok(Some(unsafe{row.fields.assume_init_mut()}))
    }
    fn near(&mut self,centre:[f64;2],t:&GroundTriangle,local_slot:usize,e:usize,meter:&mut Meter<'_>)->Result<bool>{
        if let Some(row)=self.row(t,local_slot,meter)?{
            let value=if let Some(edge)=row.edges[e]{meter.tick(4)?;edge}else{meter.tick(12)?;let value=edge(t,e);row.edges[e]=Some(value);value};
            Ok(value.near(centre))
        }else{meter.tick(12)?;Ok(edge(t,e).near(centre))}
    }
    fn source(&mut self,t:&GroundTriangle,local_slot:usize,source:&super::SourceProof<'_>,meter:&mut Meter<'_>)->Result<Option<[[f64;3];3]>>{
        let cost=if t.has_bore_source(){64}else{self.lookup_work};
        if let Some(row)=self.row(t,local_slot,meter)?{
            if let Some(proof)=row.original{meter.tick(1)?;return Ok(proof);}
            meter.tick(cost)?;let proof=source(t)?;row.original=Some(proof);Ok(proof)
        }else{meter.tick(cost)?;source(t)}
    }
    fn cast_source<'a>(&mut self,t:&'a GroundTriangle,slot:usize,source:&super::SourceProof<'_>,meter:&mut Meter<'_>)->Result<Option<CastSource<'a>>>{
        let cost=if t.has_bore_source(){64}else{self.lookup_work};
        if let Some(row)=self.row(t,slot,meter)?{
            if let Some(proof)=row.proven{meter.tick(1)?;return Ok(proof.map(|points|CastSource{ground:t,points}));}
            let raw=if let Some(raw)=row.original{meter.tick(1)?;raw}else{meter.tick(cost)?;let raw=source(t)?;row.original=Some(raw);raw};
            meter.tick(9)?;
            let proof=raw.filter(|p|cast_matches(t,*p));
            row.proven=Some(proof);Ok(proof.map(|points|CastSource{ground:t,points}))
        }else{
            meter.tick(cost+9)?;Ok(source(t)?.filter(|p|cast_matches(t,*p)).map(|points|CastSource{ground:t,points}))
        }
    }
    fn absent(&self,key:usize,meter:&mut Meter<'_>)->Result<bool>{
        meter.tick(2)?;
        let word=key/64;if word>=144{return Err(super::Error::Invalid);}
        let Some(bits)=self.no_bands.as_ref()else{return Ok(false);};
        meter.tick(1)?;
        if bits.initialized[word/64]&(1_u64<<(word%64))==0{return Ok(false);}
        // SAFETY: the initialized bit is set only after this exact word is
        // written; the array is private and no other operation sets that bit.
        Ok(unsafe{bits.words[word].assume_init()}&(1_u64<<(key%64))!=0)
    }
    fn remember_absent(&mut self,key:usize,meter:&mut Meter<'_>)->Result<()>{
        let word=key/64;if word>=144{return Err(super::Error::Invalid);}
        if self.no_bands.is_none(){meter.tick(3)?;self.no_bands=Some(Absences::new());}
        meter.tick(1)?;let bits=self.no_bands.as_mut().ok_or(super::Error::Invalid)?;
        let initialized=1_u64<<(word%64);let value=1_u64<<(key%64);
        if bits.initialized[word/64]&initialized==0{
            meter.tick(1)?;bits.words[word].write(value);bits.initialized[word/64]|=initialized;
        }else{
            // SAFETY: only initialized words reach this branch; writes above
            // precede the corresponding bit. No partial proof is published.
            unsafe{*bits.words[word].assume_init_mut()|=value;}
        }
        Ok(())
    }
}
fn step_wedge(
    top: &GroundTriangle,
    te: usize,
    a: [[f64; 3]; 3],
    road: &GroundTriangle,
    re: usize,
    b: [[f64; 3]; 3],
    wall: [[f64; 3]; 4],
) -> Option<[Cell; 2]> {
    if !cast_matches(top, a) || !cast_matches(road, b) {
        return None;
    }
    let [al, ah, bl, bh] = wall;
    let ca = a[te];
    let cb = a[(te + 1) % 3];
    for p in [b[re], b[(re + 1) % 3]] {
        let w = station(flat(al), flat(bl), flat(p))?;
        let t = station(flat(ca), flat(cb), flat(p))?;
        let low = (bl[1] - al[1]).mul_add(w, al[1]);
        let high = (bh[1] - ah[1]).mul_add(w, ah[1]);
        let delta = high - low;
        let top_height = (cb[1] - ca[1]).mul_add(t, ca[1]);
        // Same authored segment supplies topology and its actual step vector.
        // Independent TIN floor and wall sampling remains independent: no
        // absolute wall-top/floor tolerance or substituted wall plane.
        if delta <= 0. || ((p[1] + delta) - top_height).abs() > round_bound(p[1], delta, top_height)
        {
            return None;
        }
        // A vertically disjoint record cannot certify these floor families.
        if top_height < low || p[1] > high {
            return None;
        }
    }
    let mut ct = *top;
    ct.points = ct.points.map(flat);
    let mut ft = *road;
    ft.points = ft.points.map(flat);
    bands(&ct, te, a.map(flat), &ft, re, b.map(flat))
}
fn partition(
    current: &mut Vec<Cell>,
    ci: usize,
    top: usize,
    road: usize,
    a: [[f64; 3]; 3],
    edge: usize,
    meter: &mut Meter<'_>,
) -> Result<()> {
    let c = current[ci];
    let sign = side(a[edge], a[(edge + 1) % 3], a[(edge + 2) % 3]).signum();
    let (mut yes, mut no) = super::split(c, a[edge], a[(edge + 1) % 3], sign, meter)?;
    yes.winner = Some(top);
    no.winner = Some(road);
    // Both casts can land on the same side. Keep the original footprint in
    // that case; never retain an empty top cell or silently drop a tiny part.
    match (
        yes.len >= 3 && yes.area().abs() > 0.,
        no.len >= 3 && no.area().abs() > 0.,
    ) {
        (true, true) => {
            if current.len() == super::MAX_CELLS {
                return Err(super::capacity_limit("overlay cells"));
            }
            current[ci] = yes;
            current.push(no);
        }
        (true, false) => {
            current[ci].winner = Some(top);
        }
        (false, true) => {
            current[ci].winner = Some(road);
        }
        (false, false) => return Err(super::Error::Invalid),
    }
    Ok(())
}

/// Keep every Source footprint/alpha fragment and select each real floor on
/// its own side of the exact pre-cast authored boundary.
pub(super) fn repair_steps(
    current: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    index: &super::GroundIndex<'_>,
    edges: &mut Cache,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    repair_steps_mode::<false>(current,candidates,index,edges,meter)
}
pub(super) fn repair_refined_steps(
    current: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    index: &super::GroundIndex<'_>,
    edges: &mut Cache,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    repair_steps_mode::<true>(current,candidates,index,edges,meter)
}
// Ordered edge mask for a fixed pending set. This only filters the
// existing pair search. Every retained pair still needs its full proof.
// Invalidate even after an unsuccessful subtraction: it can subdivide.
fn near_mask(cells: &[Cell], candidates: &[GroundTriangle], edges: &mut Cache, meter: &mut Meter<'_>) -> Result<Option<u128>> {
    meter.tick(1)?;
    if candidates.len()>32 {return Ok(None);}
    let mut mask=0u128;
    for c in cells {
        meter.tick(2*c.len as u64)?;
        let centre=[0,1].map(|k| c.points[..c.len].iter().map(|p|p[k]).sum::<f64>()/c.len as f64);
        // A mask belongs only to the same immutable receiver bank and the
        // exact same XY test point. Hash collisions simply replace the row.
        meter.tick(5)?;
        let hash=centre[0].to_bits()^centre[1].to_bits().rotate_left(23);
        let slot=(hash.wrapping_mul(0x9e3779b97f4a7c15)>>59) as usize;
        if let Some((key,bits))=edges.nearby.as_ref().and_then(|rows|rows[slot])
            && key==centre && candidates.len()==edges.domain {
            meter.tick(candidates.len() as u64)?;
            if candidates.iter().enumerate().any(|(i,t)| (t.has_source() || bits & (7 << (3*i)) != 0) && edges.rows[i].key!=Some([t.order,t.source_code])) {
                return Err(super::Error::Foreign);
            }
            mask|=bits;
            continue;
        }
        let mut bits=0_u128;
        for (i,t) in candidates.iter().enumerate() {
            meter.tick(1)?;
            if !t.has_source(){continue;}
            let row=edges.row(t,i,meter)?.ok_or(super::Error::Foreign)?;
            // Endpoints on the same exterior side exclude the whole edge.
            // The common radius dominates every per-edge cast radius.
            meter.tick(6)?;
            let radius=t.points.iter().flat_map(|p|[p[0],p[2]])
                .map(|x|super::ulp(x as f32)).fold(0.,f64::max)*2.;
            meter.tick(3)?;
            let sides=t.points.map(|[x,_,z]|{
                u8::from(centre[0]<x-radius) | u8::from(centre[0]>x+radius)<<1
                | u8::from(centre[1]<z-radius)<<2 | u8::from(centre[1]>z+radius)<<3
            });
            for e in 0..3 {
                meter.tick(1)?;
                if sides[e]&sides[(e+1)%3]!=0 {continue;}
                let value=if let Some(value)=row.edges[e] {meter.tick(4)?;value}
                    else {meter.tick(12)?;let value=edge(t,e);row.edges[e]=Some(value);value};
                if value.near(centre) {bits|=1<<(3*i+e);}
            }
        }
        if candidates.len()==edges.domain {
            if edges.nearby.is_none(){meter.tick(32)?;edges.nearby=Some([None;32]);}
            meter.tick(3)?;
            edges.nearby.as_mut().ok_or(super::Error::Invalid)?[slot]=Some((centre,bits));
        }
        mask|=bits;
    }
    Ok(Some(mask))
}

fn near_pending(cells:&[Cell], candidates:&[GroundTriangle], slot:usize, e:usize, cached:&mut Option<u128>, edges:&mut Cache, meter:&mut Meter<'_>) -> Result<bool> {
    if cached.is_none(){*cached=near_mask(cells,candidates,edges,meter)?;}
    if let Some(mask)=cached {
        meter.tick(1)?;
        return Ok(*mask & (1<<(slot*3+e)) != 0);
    }
    for c in cells {
        meter.tick(2*c.len as u64)?;
        let centre=[0,1].map(|k|c.points[..c.len].iter().map(|p|p[k]).sum::<f64>()/c.len as f64);
        if edges.near(centre,&candidates[slot],slot,e,meter)? {return Ok(true);}
    }
    Ok(false)
}
// If an entire convex cell lies inside one final f32 bin along either
// horizontal axis, no subdivision can form a raster triangle. Leave the
// complete original cell pending for finish_cells' area and collapse checks.
fn zero_extent(c:&Cell,meter:&mut Meter<'_>)->Result<bool>{
    meter.tick(2*c.len as u64)?;
    Ok((0..2).any(|k|c.points[..c.len].iter().all(|p|p[k] as f32==c.points[0][k] as f32)))
}
fn repair_steps_mode<const REFINED_CURB:bool>(
    current: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    index: &super::GroundIndex<'_>,
    edges: &mut Cache,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    #[cfg(test)]let work_start=meter.work;
    let mut count = 0;
    let mut area = 0.;
    let end = current.len();
    for ci in 0..end {
        let c = current[ci];
        if c.winner.is_some() || zero_extent(&c,meter)? {
            continue;
        }
        let centre = [
            c.points[..c.len].iter().map(|p| p[0]).sum::<f64>() / c.len as f64,
            c.points[..c.len].iter().map(|p| p[1]).sum::<f64>() / c.len as f64,
        ];
        let mask=near_mask(std::slice::from_ref(&c),candidates,edges,meter)?;
        if mask.is_some_and(|bits|bits.count_ones()<2){continue;}
        'owned: for (ti, top) in candidates
            .iter()
            .enumerate()
            .filter(|(_, t)| t.has_source())
        {
            meter.tick(1)?;
            if mask.is_some_and(|bits| bits & (7 << (ti*3)) == 0) {continue;}
            let typed=edges.partition(index,top,meter)?;
            let kerb_owner = if !REFINED_CURB && typed.is_some_and(|p|p.2==crate::physics_source::Kind::Kerb) {
                meter.tick(24)?;
                index.curb_feature(top).map(|p|p.0)
            }else{None};
            let partition_owner = typed.filter(|p|REFINED_CURB || p.2!=crate::physics_source::Kind::Kerb);
            if REFINED_CURB&&partition_owner.is_none_or(|p|!matches!(p.2,crate::physics_source::Kind::Road|crate::physics_source::Kind::Kerb)){continue;}
            if kerb_owner.is_none() && partition_owner.is_none() {
                continue;
            }
            for te in 0..3 {
                if if let Some(bits)=mask { meter.tick(1)?; bits & (1<<(ti*3+te)) == 0 } else { !edges.near(centre, top, ti, te, meter)? } {
                    continue;
                }
                let Some(a) = edges.source(top,ti,&|t|index.source(t),meter)? else {
                    continue;
                };
                for (ri, road) in candidates
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.has_source() && t.order != top.order)
                {
                    if let Some(bits)=mask {meter.tick(1)?; if bits & (7 << (ri*3)) == 0 {continue;}}
                    let partition_peer=if REFINED_CURB{edges.partition(index,road,meter)?}else if partition_owner.is_some(){
                        edges.partition(index,road,meter)?.filter(|p|p.2!=crate::physics_source::Kind::Kerb)
                    }else{None};
                    // Refined kerbs have no invented discrete feature ID. Their
                    // actual same-World RoadDrape/Kerb lineage can independently
                    // certify an exact shared XY boundary, just as TIN/Road does.
                    // Other new family combinations remain ineligible. Below,
                    // opposite interiors, casts, finite bands and both original
                    // receiver planes are still required; proximity proves none.
                    let partition_pair=partition_owner.zip(partition_peer).is_some_and(|(a,b)|{
                        use crate::physics_source::Kind;
                        a.0==b.0&&if REFINED_CURB{
                            matches!((a.2,b.2),(Kind::Kerb,Kind::Road)|(Kind::Road,Kind::Kerb))
                        }else{a.1==b.1||a.2!=b.2}
                    });
                    if !partition_pair
                        && !kerb_owner.is_some_and(|owner| index.curb_road(owner,road))
                    {
                        continue;
                    }
                    for re in 0..3 {
                        if if let Some(bits)=mask { meter.tick(1)?; bits & (1<<(ri*3+re)) == 0 } else { !edges.near(centre, road, ri, re, meter)? } {
                            continue;
                        }
                        let Some(b) = edges.source(road,ri,&|t|index.source(t),meter)? else {
                            continue;
                        };
                        if !possible_band(a,te,b,re,meter)? {continue;}
                        meter.tick(112)?;
                        // Bound before any wall lookup: this cell must be in the
                        // actual XY cast wedge between exactly adjacent sources.
                        let mut ct = *top;
                        ct.points = ct.points.map(flat);
                        let mut ft = *road;
                        ft.points = ft.points.map(flat);
                        let Some(w) = bands_overlapping(&ct, te, a.map(flat), &ft, re, b.map(flat))
                        else {
                            continue;
                        };
                        meter.tick(
                            (w.iter().map(|w| w.len).sum::<usize>() * c.len) as u64
                                + u64::from(w[1].len != 0) * 16,
                        )?;
                        if !w.iter().any(|w| w.len >= 3 && contains(w, &c)) {
                            continue;
                        }
                        // The same captured TIN, RoadDrape or their real clipped
                        // boundary owns both faces. `bands` requires source-edge
                        // collinearity, opposite interiors and matching casts.
                        // Keep both original receiver planes across the step.
                        let certified = partition_pair
                            || index.kerb_pair(top, road, meter, &mut |x, y, meter| {
                                meter.tick(100)?;
                                Ok(quad(x, y)
                                    .and_then(|q| step_wedge(top, te, a, road, re, b, q))
                                    .is_some())
                            })?;
                        if !certified {
                            continue;
                        }
                        partition(current, ci, ti, ri, a, te, meter)?;
                        count += 1;
                        area += c.area().abs();
                        break 'owned;
                    }
                }
            }
        }
    }
    #[cfg(test)]super::work_probe::add(4,work_start,meter.work);
    Ok((count, area))
}

fn round_bound(a: f64, b: f64, c: f64) -> f64 {
    // Error in restoring a captured local coordinate and affine f64 arithmetic;
    // this is not a world-space/f32 coverage tolerance.
    32. * f64::EPSILON * (a.abs() + b.abs() + c.abs() + 1.)
}
fn line_station(a: [f64; 3], b: [f64; 3], p: [f64; 3]) -> Option<f64> {
    // Independent Source clipping and local capture restoration can differ by
    // the last f64 arithmetic bit at an otherwise identical endpoint.
    for (end, t) in [(a, 0.), (b, 1.)] {
        if (0..3).all(|k| {
            (p[k] as f32).to_bits() == (end[k] as f32).to_bits()
                && (p[k] - end[k]).abs() <= round_bound(p[k], end[k], 0.)
        }) {
            return Some(t);
        }
    }
    let k = if (b[0] - a[0]).abs() > (b[2] - a[2]).abs() {
        0
    } else {
        2
    };
    let t = (p[k] - a[k]) / (b[k] - a[k]);
    if !t.is_finite() {
        return None;
    }
    (0..3)
        .all(|k| ((b[k] - a[k]).mul_add(t, a[k]) - p[k]).abs() <= round_bound(a[k], b[k], p[k]))
        .then_some(t)
}
fn station(a: [f64; 3], b: [f64; 3], p: [f64; 3]) -> Option<f64> {
    line_station(a, b, p).filter(|t| (0. ..=1.).contains(t))
}
fn cast_matches(t: &GroundTriangle, s: [[f64; 3]; 3]) -> bool {
    s.iter()
        .zip(t.points)
        .all(|(s, p)| (0..3).all(|k| (s[k] as f32).to_bits() == (p[k] as f32).to_bits()))
}
fn side(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    cross([b[0] - a[0], b[2] - a[2]], [c[0] - a[0], c[2] - a[2]])
}
// Every full certificate (including a stepped one) requires opposite
// interiors and two collinear XZ endpoints. Test the endpoint farther
// from a shared corner first, before preparing copies or checking heights.
fn possible_band(a:[[f64;3];3],i:usize,b:[[f64;3];3],j:usize,meter:&mut Meter<'_>)->Result<bool>{
    let (u,v)=(a[i],a[(i+1)%3]);
    meter.tick(4)?;
    if side(u,v,a[(i+2)%3])*side(u,v,b[(j+2)%3])>=0. {return Ok(false);}
    let p=flat(b[j]);
    let q=flat(b[(j+1)%3]);
    let (u,v)=(flat(u),flat(v));
    // Both stations are endpoints. cast_band refuses this full interval
    // before constructing any wedge, independent of edge orientation.
    if (p==u && q==v)||(p==v && q==u){return Ok(false);}
    let axis=if (v[0]-u[0]).abs()>(v[2]-u[2]).abs(){0}else{2};
    meter.tick(3)?;
    let lo=u[axis].min(v[axis]);let hi=u[axis].max(v[axis]);
    // At most an endpoint is shared across disjoint station intervals.
    // Leave arithmetic-near endpoints for the original station test.
    let guard=round_bound(lo,hi,p[axis].abs().max(q[axis].abs()));
    if p[axis].max(q[axis])<lo-guard || p[axis].min(q[axis])>hi+guard{return Ok(false);}
    let (first,last)=if p==u||p==v {(q,p)}else{(p,q)};
    for x in [first,last]{
        meter.tick(4)?;
        if x==u||x==v {continue;}
        // A successful line_station must reconstruct the minor coordinate
        // to round_bound. Test its determinant with extra arithmetic
        // headroom; all survivors still run the full station certificate.
        let bound=round_bound(u[0],v[0],x[0])+round_bound(u[2],v[2],x[2]);
        if side(u,v,x).abs()>4.*bound*(hi-lo){return Ok(false);}
    }
    Ok(true)
}
// Walkways and road lanes both use RoadDrape. Street depth lowers
// the carriageway by exactly KERB_HEIGHT at a full step. Demand an
// entire finer edge on the lifted coarse edge in XYZ, with opposite
// interiors. Only use this virtual height for the station certificate.
fn full_street_step(
    coarse:&GroundTriangle,ce:usize,a:[[f64;3];3],
    fine:&GroundTriangle,fe:usize,b:[[f64;3];3],
)->Option<[Cell;2]>{
    if !cast_matches(coarse,a) || !cast_matches(fine,b){return None;}
    let raised=a.map(|[x,y,z]|[x,y+crate::kerb_height::KERB_HEIGHT,z]);
    let upper=GroundTriangle{points:raised.map(|p|p.map(|v|f64::from(v as f32))),..*coarse};
    bands(&upper,ce,raised,fine,fe,b)
}
fn bands(
    coarse: &GroundTriangle,
    ce: usize,
    a: [[f64; 3]; 3],
    fine: &GroundTriangle,
    fe: usize,
    b: [[f64; 3]; 3],
) -> Option<[Cell; 2]> {
    cast_band::<false,false,false>(coarse, ce, a, fine, fe, b)
}
fn bands_overlapping(
    coarse: &GroundTriangle,
    ce: usize,
    a: [[f64; 3]; 3],
    fine: &GroundTriangle,
    fe: usize,
    b: [[f64; 3]; 3],
) -> Option<[Cell; 2]> {
    cast_band::<true,false,false>(coarse, ce, a, fine, fe, b)
}
// The dominant coordinate is usually sufficient. At an independently
// clipped endpoint the two restored axes can round in opposite directions.
// Require one common parameter in the intersection of the original XYZ
// error intervals. Reconstruct and check every component with the same
// bound as the direct calculation. As in line_station the proof is for
// the line. cast_band clips back to the common interval of the two edges.
fn endpoint_station(a:[f64;3],b:[f64;3],p:[f64;3])->Option<f64>{
    if ![a,b].iter().any(|q|q.map(|x|x as f32)==p.map(|x|x as f32)){return None;}
    let (mut lo,mut hi)=(f64::NEG_INFINITY,f64::INFINITY);
    for k in 0..3{
        let d=b[k]-a[k];
        if d==0.{continue;}
        let centre=(p[k]-a[k])/d;
        let radius=round_bound(a[k],b[k],p[k])/d.abs();
        lo=lo.max(centre-radius);
        hi=hi.min(centre+radius);
    }
    if !lo.is_finite() || !hi.is_finite() || lo>hi{return None;}
    let t=lo+(hi-lo)*0.5;
    (0..3).all(|k|((b[k]-a[k]).mul_add(t,a[k])-p[k]).abs()<=round_bound(a[k],b[k],p[k])).then_some(t)
}
fn cast_band<const PARTIAL: bool,const CAST_PROVEN:bool,const JOINT:bool>(
    coarse: &GroundTriangle,
    ce: usize,
    a: [[f64; 3]; 3],
    fine: &GroundTriangle,
    fe: usize,
    b: [[f64; 3]; 3],
) -> Option<[Cell; 2]> {
    if !CAST_PROVEN&&(!cast_matches(coarse, a) || !cast_matches(fine, b)) {
        return None;
    }
    let (a0, a1) = (a[ce], a[(ce + 1) % 3]);
    let (mut b0, mut b1) = (fine.points[fe], fine.points[(fe + 1) % 3]);
    let at_source = if PARTIAL { line_station } else { station };
    let parameter=|p|at_source(a0,a1,p).or_else(|| if JOINT{endpoint_station(a0,a1,p)}else{None});
    let mut t0 = parameter(b[fe])?;
    let mut t1 = parameter(b[(fe + 1) % 3])?;
    // Once source collinearity is proved, an exactly shared final XYZ endpoint
    // is the same receiver vertex. Do not construct an artificial tiny end
    // edge from its independent pre-cast source interpolation station.
    for (t, p) in [(&mut t0, b0), (&mut t1, b1)] {
        if p == coarse.points[ce] {
            *t = 0.;
        } else if p == coarse.points[(ce + 1) % 3] {
            *t = 1.;
        }
    }
    if t0 == t1 || (t0 == 0. && t1 == 1.) || (t1 == 0. && t0 == 1.) {
        return None;
    }
    // Both genuine interiors must be on opposite sides of this SAME source
    // edge. Two nearby surfaces, a hole or an unequal-height join cannot pass.
    if side(a0, a1, a[(ce + 2) % 3]) * side(a0, a1, b[(fe + 2) % 3]) >= 0. {
        return None;
    }
    if t1 < t0 {
        std::mem::swap(&mut t0, &mut t1);
        std::mem::swap(&mut b0, &mut b1);
    }
    // Independent Source clipping can leave neither edge contained in the
    // other. Use only their exact common interval, on BOTH actual cast edges.
    let f0 = b0;
    let f1 = b1;
    let (u0, u1) = if PARTIAL {
        let raw0 = t0;
        let raw1 = t1;
        t0 = t0.max(0.);
        t1 = t1.min(1.);
        if t0 >= t1 {
            return None;
        }
        let length = raw1 - raw0;
        if !length.is_finite() {
            return None;
        }
        let u0 = (t0 - raw0) / length;
        let u1 = (t1 - raw0) / length;
        if ![u0, u1]
            .into_iter()
            .all(|u| u.is_finite() && (0. ..=1.).contains(&u))
        {
            return None;
        }
        let fine_at = |u: f64| {
            if u == 0. {
                f0
            } else if u == 1. {
                f1
            } else {
                std::array::from_fn(|k| (f1[k] - f0[k]).mul_add(u, f0[k]))
            }
        };
        b0 = fine_at(u0);
        b1 = fine_at(u1);
        (u0, u1)
    } else {
        // The established nested certificate already proved both stations
        // inside [0,1]. It needs neither a second proof nor interval clipping.
        (0., 1.)
    };
    let p0 = coarse.points[ce];
    let p1 = coarse.points[(ce + 1) % 3];
    let at = |t: f64| std::array::from_fn(|k| (p1[k] - p0[k]).mul_add(t, p0[k]));
    let c0: [f64; 3] = at(t0);
    let c1: [f64; 3] = at(t1);
    // The wedge is bounded individually by the actual final-f32 rounding
    // intervals of its source endpoints and coarse endpoints, in XYZ.
    for (t, u, p, c) in [(t0, u0, b0, c0), (t1, u1, b1, c1)] {
        for k in 0..3 {
            let radius = |v: f64| {
                let f = v as f32;
                f64::from((f.next_up() - f).abs().max((f - f.next_down()).abs())) * 0.5
            };
            let fine_radius = if PARTIAL {
                (1. - u) * radius(f0[k]) + u * radius(f1[k])
            } else {
                radius(p[k])
            };
            let bound = fine_radius + (1. - t) * radius(p0[k]) + t * radius(p1[k]);
            if (p[k] - c[k]).abs() > bound + round_bound(p[k], c[k], 0.) {
                return None;
            }
        }
    }
    let d0 = side(p0, p1, b0);
    let d1 = side(p0, p1, b1);
    if d0 * d1 < 0. {
        // The real cast edges cross INSIDE both finite intervals. A convex
        // hull would invent coverage; retain the two exact triangular lobes.
        let t = d0 / (d0 - d1);
        if !(0. ..=1.).contains(&t) {
            return None;
        }
        let intersection = [
            (b1[0] - b0[0]).mul_add(t, b0[0]),
            0.,
            (b1[2] - b0[2]).mul_add(t, b0[2]),
        ];
        station(flat(c0), flat(c1), intersection)?;
        let mut pieces = [Cell::empty(None), Cell::empty(None)];
        for (out, points) in pieces
            .iter_mut()
            .zip([[b0, intersection, c0], [intersection, b1, c1]])
        {
            for p in points {
                out.push([p[0], p[2], 0.]).ok()?;
            }
            if out.len != 3 || out.area() == 0. {
                return None;
            }
        }
        return Some(pieces);
    }
    let mut out = Cell::empty(None);
    for p in [b0, b1, c1, c0] {
        out.push([p[0], p[2], 0.]).ok()?;
    }
    if out.len > 1 && out.points[0] == out.points[out.len - 1] {
        out.len -= 1;
    }
    if out.len < 3 || out.area().abs() <= super::AREA_EPS {
        return None;
    }
    let sign = out.area().signum();
    let mut reflex = None;
    for i in 0..out.len {
        let a = out.points[i];
        let b = out.points[(i + 1) % out.len];
        let c = out.points[(i + 2) % out.len];
        if cross([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]) * sign < 0. {
            // A rounded endpoint may turn inward without either finite edge
            // crossing. Only a simple quad has exactly one such corner.
            if out.len != 4 || reflex.replace((i+1)%4).is_some(){return None;}
        }
    }
    if let Some(i)=reflex {
        let mut parts=[Cell::empty(None),Cell::empty(None)];
        for (part,offsets) in parts.iter_mut().zip([[0,1,2],[0,2,3]]) {
            for k in offsets {part.push(out.points[(i+k)%4]).ok()?;}
            if part.len!=3 || part.area()*sign<=0. {return None;}
        }
        return Some(parts);
    }
    Some([out, Cell::empty(None)])
}
fn contains(w: &Cell, c: &Cell) -> bool {
    let sign = w.area().signum();
    (0..w.len).all(|i| {
        let a = w.points[i];
        let b = w.points[(i + 1) % w.len];
        c.points[..c.len].iter().all(|p| {
            let d = cross([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]) * sign;
            let arithmetic = round_bound(a[0], b[0], p[0]) * (b[1] - a[1]).abs()
                + round_bound(a[1], b[1], p[1]) * (b[0] - a[0]).abs();
            d >= -arithmetic
        })
    })
}
pub(super) fn repair(
    current: &mut [Cell],
    candidates: &[GroundTriangle],
    source: &super::SourceProof<'_>,
    edges: &mut Cache,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    #[cfg(test)]let work_start=meter.work;
    let result=if candidates.len()<=32{repair_bounded(current,candidates,source,edges,meter)}else{repair_scan::<false>(current,candidates,source,edges,meter)};
    #[cfg(test)]super::work_probe::add(2,work_start,meter.work);
    result
}
#[allow(clippy::too_many_arguments)]
fn owns_pair<const PARTIAL:bool>(c:&Cell,coarse:&GroundTriangle,ce:usize,a:[[f64;3];3],fine:&GroundTriangle,fe:usize,b:[[f64;3];3],meter:&mut Meter<'_>)->Result<Option<bool>>{
    meter.tick(if PARTIAL{112}else{64})?;
    contains_band(c,if PARTIAL{bands_overlapping(coarse,ce,a,fine,fe,b)}else{bands(coarse,ce,a,fine,fe,b)},meter)
}
#[allow(clippy::too_many_arguments)]
fn owns_proven_pair(c:&Cell,ce:usize,a:CastSource<'_>,fe:usize,b:CastSource<'_>,meter:&mut Meter<'_>)->Result<Option<bool>>{
    if !possible_band(a.points,ce,b.points,fe,meter)? {return Ok(None);}
    // Both nine-coordinate cast checks were paid and executed by cast_source.
    // The checked token carries its own immutable receiver. The API cannot
    // supply another receiver independently of that coupled proof.
    meter.tick(46)?;
    contains_band(c,cast_band::<false,true,false>(a.ground,ce,a.points,b.ground,fe,b.points),meter)
}
fn contains_band(c:&Cell,w:Option<[Cell;2]>,meter:&mut Meter<'_>)->Result<Option<bool>>{
    if let Some(w)=w{
        meter.tick((w.iter().map(|w|w.len).sum::<usize>()*c.len)as u64+u64::from(w[1].len!=0)*16)?;
        return Ok(Some(w.iter().any(|w|w.len>=3&&contains(w,c))));
    }
    Ok(None)
}
fn repair_bounded(current:&mut[Cell],candidates:&[GroundTriangle],source:&super::SourceProof<'_>,edges:&mut Cache,meter:&mut Meter<'_>)->Result<(usize,f64)>{
    let mut count=0;let mut area=0.;
    if !candidates.iter().any(GroundTriangle::has_source){return Ok((0,0.));}
    for c in current.iter_mut().filter(|c|c.winner.is_none()){
        if zero_extent(c,meter)? {continue;}
        let mask=near_mask(std::slice::from_ref(c),candidates,edges,meter)?.ok_or(super::Error::Invalid)?;
        let nearby=||{
            let mut bits=mask;
            std::iter::from_fn(move ||{
                if bits==0{return None;}
                let bit=bits.trailing_zeros() as usize;
                bits&=bits-1;
                Some((bit/3,bit%3))
            })
        };
        'owned:for (ci,ce) in nearby(){
            meter.tick(3)?;let coarse=&candidates[ci];
            let Some(a)=edges.cast_source(coarse,ci,source,meter)? else{continue;};
            for (fi,fe) in nearby(){
                meter.tick(3)?;let fine=&candidates[fi];
                if fine.order==coarse.order{continue;}
                let Some(b)=edges.cast_source(fine,fi,source,meter)? else{continue;};
                // Only absence of an immutable pair certificate is cached.
                // A positive band is still tested against every real cell.
                let key=(ci*3+ce)*96+fi*3+fe;
                if edges.absent(key,meter)?{continue;}
                let owned=owns_proven_pair(c,ce,a,fe,b,meter)?;
                if owned.is_none(){edges.remember_absent(key,meter)?;}
                if owned==Some(true){
                    c.winner=Some(ci);count+=1;area+=c.area().abs();break 'owned;
                }
            }
        }
    }
    Ok((count,area))
}
fn repair_scan<const PARTIAL:bool>(current:&mut[Cell],candidates:&[GroundTriangle],source:&super::SourceProof<'_>,edges:&mut Cache,meter:&mut Meter<'_>)->Result<(usize,f64)>{
    let mut count = 0;
    let mut area = 0.;
    for c in current.iter_mut().filter(|c| c.winner.is_none()) {
        let centre = [
            c.points[..c.len].iter().map(|p| p[0]).sum::<f64>() / c.len as f64,
            c.points[..c.len].iter().map(|p| p[1]).sum::<f64>() / c.len as f64,
        ];
        'owned: for (ci, coarse) in candidates
            .iter()
            .enumerate()
            .filter(|(_, t)| t.has_source())
        {
            for ce in 0..3 {
                if !edges.near(centre, coarse, ci, ce, meter)? {
                    continue;
                }
                let Some(a) = edges.source(coarse,ci,source,meter)? else {
                    continue;
                };
                for (fi,fine) in candidates
                    .iter()
                    .enumerate()
                    .filter(|(_,t)| t.has_source() && t.order != coarse.order)
                {
                    for fe in 0..3 {
                        if !edges.near(centre, fine, fi, fe, meter)? {
                            continue;
                        }
                        let Some(b) = edges.source(fine,fi,source,meter)? else {
                            continue;
                        };
                        if owns_pair::<PARTIAL>(c,coarse,ce,a,fine,fe,b,meter)?==Some(true) {
                                c.winner = Some(ci);
                                count += 1;
                                area += c.area().abs();
                                break 'owned;
                        }
                    }
                }
            }
        }
    }
    Ok((count, area))
}

fn keep_fragment(out: &mut Vec<Cell>, c: Cell, meter: &mut Meter<'_>) -> Result<()> {
    meter.tick(1 + c.len as u64)?;
    // No area epsilon: even a tiny positive remainder still needs proof.
    if c.len < 3 || c.area() == 0. {
        return Ok(());
    }
    if out.len() == super::MAX_CELLS || out.len() == out.capacity() {
        return Err(super::capacity_limit("seam union cells"));
    }
    out.push(c);
    Ok(())
}
fn overlap(mut c: Cell, w: &Cell, meter: &mut Meter<'_>) -> Result<Cell> {
    meter.tick(w.len as u64)?;
    let sign = w.area().signum();
    for i in 0..w.len {
        meter.tick(1 + c.len as u64)?;
        if c.len < 3 || c.area() == 0. {
            break;
        }
        let a = w.points[i];
        let b = w.points[(i + 1) % w.len];
        c = super::split(c, [a[0], 0., a[1]], [b[0], 0., b[1]], sign, meter)?.0;
    }
    Ok(c)
}
/// Subtract ONE exact convex certificate from pending polygons. Covered and
/// outside fragments partition the original XY/alpha polygon; no hull/area vote.
fn subtract<const WHOLE:bool>(
    pending: &mut Vec<Cell>,
    covered: &mut Vec<Cell>,
    w: &Cell,
    winner: usize,
    meter: &mut Meter<'_>,
) -> Result<bool> {
    let mut progress = false;
    let end = pending.len();
    for at in (0..end).rev() {
        let original = pending[at];
        if WHOLE {
            meter.tick((w.len*original.len) as u64)?;
            if contains(w,&original) {
                meter.tick((pending.len()-at) as u64)?;
                pending.remove(at);
                let mut inside=original;inside.winner=Some(winner);
                keep_fragment(covered,inside,meter)?;
                if pending.len()+covered.len()-1>super::MAX_CELLS {
                    return Err(super::capacity_limit("seam union partition"));
                }
                progress=true;continue;
            }
            // A separating edge leaves the complete polygon pending. Do not
            // subdivide it along the extensions of unrelated earlier edges.
            let sign=w.area().signum();
            meter.tick((w.len*original.len) as u64)?;
            if (0..w.len).any(|i| {
                let a=w.points[i];let b=w.points[(i+1)%w.len];
                original.points[..original.len].iter().all(|p|
                    cross([b[0]-a[0],b[1]-a[1]],[p[0]-a[0],p[1]-a[1]])*sign<=0.)
            }){continue;}
            // A near-collinear remainder can have zero rounded intersection
            // area while still spanning two adjoining finite certificates.
            // Partition BOTH sides once and classify every retained fragment
            // with the same bounded arithmetic containment proof. Never use
            // an area epsilon to discard an unproved remainder.
            meter.tick((pending.len()-at) as u64)?;
            pending.remove(at);
            let mut rest=original;
            for i in 0..w.len {
                if rest.len<3||rest.area()==0. {break;}
                let a=w.points[i];let b=w.points[(i+1)%w.len];
                let (yes,no)=super::split(rest,[a[0],0.,a[1]],[b[0],0.,b[1]],sign,meter)?;
                progress|=classify_fragment(pending,covered,no,w,winner,meter)?;
                rest=yes;
            }
            progress|=classify_fragment(pending,covered,rest,w,winner,meter)?;
            continue;
        }
        let inside = overlap(original, w, meter)?;
        if inside.len < 3 || inside.area() == 0. {
            continue;
        }
        // The first pass proves a real intersection before changing either
        // bank. Empty intersections must not subdivide a refused real hole.
        meter.tick((pending.len() - at) as u64)?;
        pending.remove(at);
        let mut rest = original;
        let sign = w.area().signum();
        for i in 0..w.len {
            if rest.len < 3 || rest.area() == 0. {
                break;
            }
            let a = w.points[i];
            let b = w.points[(i + 1) % w.len];
            let (yes, no) = super::split(rest, [a[0], 0., a[1]], [b[0], 0., b[1]], sign, meter)?;
            keep_fragment(pending, no, meter)?;
            rest = yes;
            // One unchanged original cell remains as the rollback witness.
            if pending.len() + covered.len() - 1 > super::MAX_CELLS {
                return Err(super::capacity_limit("seam union partition"));
            }
        }
        let mut inside = inside;
        inside.winner = Some(winner);
        keep_fragment(covered, inside, meter)?;
        if pending.len() + covered.len() - 1 > super::MAX_CELLS {
            return Err(super::capacity_limit("seam union partition"));
        }
        progress = true;
    }
    Ok(progress)
}
fn classify_fragment(
    pending:&mut Vec<Cell>,covered:&mut Vec<Cell>,mut c:Cell,w:&Cell,winner:usize,meter:&mut Meter<'_>,
) -> Result<bool> {
    meter.tick(1+c.len as u64)?;
    if c.len<3||c.area()==0. {return Ok(false);}
    meter.tick((c.len*w.len) as u64)?;
    let owned=contains(w,&c);
    if owned {c.winner=Some(winner);keep_fragment(covered,c,meter)?;}
    else {keep_fragment(pending,c,meter)?;}
    if pending.len()+covered.len()-1>super::MAX_CELLS {
        return Err(super::capacity_limit("seam union partition"));
    }
    Ok(owned)
}
/// Error-only extension for a T junction spanning several individually proven
/// cast wedges. Reuses the TWO already paid512-cell banks; no new allocation.
/// A partially proved original cell is restored unchanged, so fragmenting a
/// real hole can never make it pass the ordinary quantization/sliver policy.
pub(super) fn repair_union(
    current: &mut Vec<Cell>,
    pending: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    source: &super::SourceProof<'_>,
    edges: &mut Cache,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    repair_union_mode::<false>(current,pending,candidates,source,None,edges,meter)
}
pub(super) fn repair_refined_union(
    current: &mut Vec<Cell>,
    pending: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    source: &super::SourceProof<'_>,
    index: &super::GroundIndex<'_>,
    edges: &mut Cache,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    repair_union_mode::<true>(current,pending,candidates,source,Some(index),edges,meter)
}
// Require the entire remaining set to collapse onto ONE final line.
// Independently rounded fragments alone cannot prove this.
fn collapsed_end(pending: &[Cell],meter:&mut Meter<'_>)->Result<bool>{
    let mut origin=None;
    let mut second=None;
    for cell in pending {
        meter.tick(4*cell.len as u64)?;
        for p in &cell.points[..cell.len] {
            let xy=[0,1].map(|k|f64::from(p[k] as f32));
            let start=*origin.get_or_insert(xy);
            if xy!=start {
                let end=*second.get_or_insert(xy);
                if super::super::area(&[start,end,xy])!=0. {return Ok(false);}
            }
        }
    }
    Ok(true)
}
// Splits across adjoining certificates can leave an arithmetic remnant
// spanning both intervals along a single real final edge. Only the complete
// finite edge of an authenticated receiver can own such a polygon.
fn edge_owner(c:&Cell,candidates:&[GroundTriangle],meter:&mut Meter<'_>)->Result<Option<usize>> {
    for (i,t) in candidates.iter().enumerate(){
        meter.tick(1)?;
        if !t.has_source(){continue;}
        for e in 0..3 {
            let a=flat(t.points[e]);
            let b=flat(t.points[(e+1)%3]);
            let mut ok=true;
            for p in &c.points[..c.len] {
                meter.tick(24)?;
                if station(a,b,[p[0],0.,p[1]]).is_none(){ok=false;break;}
            }
            if ok{return Ok(Some(i));}
        }
    }
    Ok(None)
}
fn repair_union_mode<const REFINED:bool>(
    current: &mut Vec<Cell>,
    pending: &mut Vec<Cell>,
    candidates: &[GroundTriangle],
    source: &super::SourceProof<'_>,
    index: Option<&super::GroundIndex<'_>>,
    edges: &mut Cache,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    #[cfg(test)]let work_start=meter.work;
    meter.tick(1)?;
    if meter.bytes > meter.limits.bytes {
        return Err(super::Error::Limit);
    }
    let mut count = 0;
    let mut area = 0.;
    let end = current.len();
    for at in (0..end).rev() {
        let original = current[at];
        if original.winner.is_some() || zero_extent(&original,meter)? {
            continue;
        }
        let checkpoint = current.len();
        pending.clear();
        keep_fragment(pending, original, meter)?;
        // A collapsed fan can supply one or several intervals of a
        // longer seam. Certify these first so each remaining piece gets
        // its own near-edge query. The same rollback covers all pieces.
        if REFINED && !collapsed_end(pending, meter)? {
            collapsed::join::<false>(original, current, pending, candidates, index.ok_or(super::Error::Foreign)?, meter)?;
        }
        if REFINED && !collapsed_end(pending, meter)? {
            cut_road::join(current,pending,candidates,index.ok_or(super::Error::Foreign)?,edges,meter)?;
        }
        // After single-band repair the absence bitmap can be reused. A
        // complete subtraction consumes this ordered pair on every pending
        // piece. Descendants are subsets: clipping against it again can
        // only manufacture rounding slivers. Newly near pairs remain eligible.
        let once = candidates.len() <= 32;
        if once { meter.tick(1)?; edges.no_bands=None; }
        loop {
            let mut progress = false;
        let mut mask=near_mask(pending,candidates,edges,meter)?;
            if mask.is_some_and(|bits|bits.count_ones()<2){break;}
            'pairs: for (ci, coarse) in candidates.iter().enumerate() {
                meter.tick(1)?;
                if !coarse.has_source() || mask.is_some_and(|bits|bits & (7<<(3*ci))==0) {
                    continue;
                }
                for ce in 0..3 {
                    meter.tick(1)?;
                    if !near_pending(pending,candidates,ci,ce,&mut mask,edges,meter)? {
                        continue;
                    }
                    let original=edges.source(coarse,ci,source,meter)?;
                    let Some(a) = original else {
                        continue;
                    };
                    for (fi,fine) in candidates.iter().enumerate() {
                        meter.tick(1)?;
                        if !fine.has_source() || fine.order == coarse.order || mask.is_some_and(|bits|bits & (7<<(3*fi))==0) {
                            continue;
                        }
                        for fe in 0..3 {
                            meter.tick(1)?;
                            if !near_pending(pending,candidates,fi,fe,&mut mask,edges,meter)? {
                                continue;
                            }
                            let key=(ci*3+ce)*96+fi*3+fe;
                            if once {
                                if edges.absent(key,meter)? {continue;}
                                edges.remember_absent(key,meter)?;
                            }
                            let original=edges.source(fine,fi,source,meter)?;
                            let Some(b) = original else {
                                continue;
                            };
                            if !possible_band(a,ce,b,fe,meter)? {continue;}
                            let mut stepped=false;
                            let wedges=if REFINED {
                                let index=index.ok_or(super::Error::Foreign)?;
                                stepped=edges.partition(index,coarse,meter)?.zip(edges.partition(index,fine,meter)?)
                                        .is_some_and(|(x,y)| {
                                            use crate::physics_source::Kind;
                                            x.0==y.0&&if x.2==Kind::Kerb||y.2==Kind::Kerb {
                                                matches!((x.2,y.2),(Kind::Kerb,Kind::Road)|(Kind::Road,Kind::Kerb))
                                            }else{x.1==y.1||x.2!=y.2}
                                        });
                                meter.tick(112)?;
                                if stepped {
                                    // Source() already authenticated all XYZ
                                    // casts. Only same-World typed partitions
                                    // may use the exact shared XY step edge.
                                    let mut c=*coarse;c.points=c.points.map(flat);
                                    let mut f=*fine;f.points=f.points.map(flat);
                                    let ordinary=bands_overlapping(&c,ce,a.map(flat),&f,fe,b.map(flat));
                                    if ordinary.is_none()
                                        && matches!(index.refined_curb_partition(coarse),Some((_,_,crate::physics_source::Kind::Kerb)))
                                        && index.road_drape(fine).is_some(){
                                        meter.tick(192)?;
                                        let lift=|mut p:[f64;3]|{p[1]+=crate::kerb_height::KERB_HEIGHT;p};
                                        let raised=b.map(lift);
                                        let f=GroundTriangle{points:raised.map(|p|p.map(|x|f64::from(x as f32))),..*fine};
                                        cast_band::<true,false,true>(coarse,ce,a,&f,fe,raised)
                                    }else{ordinary}
                                }else{
                                    let ordinary=bands_overlapping(coarse,ce,a,fine,fe,b);
                                    if ordinary.is_none() && index.road_drape(coarse).is_some()
                                        && index.road_drape(coarse)==index.road_drape(fine) {
                                        meter.tick(156)?;
                                        let step=full_street_step(coarse,ce,a,fine,fe,b);
                                        stepped=step.is_some();
                                        step
                                    }else{ordinary}
                                }
                            }else{meter.tick(64)?;bands(coarse,ce,a,fine,fe,b)};
                            if let Some(wedges) = wedges {
                                for w in &wedges {
                                    if w.len < 3 {
                                        continue;
                                    }
                                    let first=current.len();
                                    mask=None;
                                    progress |= subtract::<REFINED>(pending, current, w, ci, meter)?;
                                    if stepped {
                                        let end=current.len();
                                        for at in first..end {partition(current,at,ci,fi,a,ce,meter)?;}
                                        if pending.len()+current.len()-1>super::MAX_CELLS {
                                            return Err(super::capacity_limit("seam step union partition"));
                                        }
                                    }
                                    if pending.is_empty() {
                                        break 'pairs;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if pending.is_empty() || !progress {
                break;
            }
        }
        if once { meter.tick(1)?; edges.no_bands=None; }
        if REFINED && current.len()>checkpoint {
            for j in (0..pending.len()).rev() {
                if let Some(i)=edge_owner(&pending[j],candidates,meter)? {
                    meter.tick((pending.len()-j) as u64)?;
                    let mut part=pending.remove(j);
                    part.winner=Some(i);
                    keep_fragment(current,part,meter)?;
                }
            }
        }
        if REFINED && !pending.is_empty() && !collapsed_end(pending,meter)? {
            collapsed::join::<true>(original,current,pending,candidates,index.ok_or(super::Error::Foreign)?,meter)?;
        }
        if REFINED && !pending.is_empty() && current.len()>checkpoint && !collapsed_end(pending,meter)? {
            collapsed::road_join(current,pending,candidates,index.ok_or(super::Error::Foreign)?,meter)?;
        }
        if REFINED && !pending.is_empty() && !collapsed_end(pending,meter)? {
            collapsed::split_road(current,pending,candidates,index.ok_or(super::Error::Foreign)?,meter)?;
            if !pending.is_empty() && !collapsed_end(pending,meter)? {
                collapsed::road_cut(current,pending,candidates,index.ok_or(super::Error::Foreign)?,meter)?;
            }
        }
        if REFINED && !pending.is_empty() && current.len()>checkpoint && collapsed_end(pending,meter)? {
            // Keep the unresolved end for finish_cells, including area and
            // final raster validation. Only the certified pieces earn credit.
            meter.tick((current.len()-at) as u64)?;
            area+=current[checkpoint..].iter().map(|p|p.area().abs()).sum::<f64>();
            current.remove(at);
            for rest in pending.drain(..){keep_fragment(current,rest,meter)?;}
            count+=1;
        } else if pending.is_empty() {
            meter.tick((current.len() - at) as u64)?;
            current.remove(at);
            count += 1;
            area += original.area().abs();
        } else {
            meter.tick((current.len() - checkpoint) as u64)?;
            current.truncate(checkpoint);
        }
    }
    pending.clear();
    #[cfg(test)]super::work_probe::add(3,work_start,meter.work);
    Ok((count, area))
}

/// Error-only final fallback AFTER the established union and authored steps.
/// Keep an entire footprint already proved inside one exact partial XYZ band;
/// no height flattening, polygon re-clipping, new bank or tolerance is involved.
#[cfg(test)]
pub(super) fn repair_partial(
    current: &mut [Cell],
    candidates: &[GroundTriangle],
    source: &super::SourceProof<'_>,
    edges: &mut Cache,
    meter: &mut Meter<'_>,
) -> Result<(usize, f64)> {
    meter.tick(current.len() as u64)?;
    repair_scan::<true>(current,candidates,source,edges,meter)
}

#[cfg(test)]
#[path = "source_seam_union_tests.rs"]
mod union_tests;
#[cfg(test)]
#[path = "source_seam_native_tests.rs"]
mod native_tests;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_hradcanska_draped_step_requires_two_exact_xyz_stations() {
        let lane = [
            [-5098.374981307698,38.229014282226565,-4553.1198359655145],
            [-5080.613949844823,38.19901437523152,-4554.539688146698],
            [-5098.341399169548,38.22891549721978,-4553.14004743755],
        ];
        let spoke = [
            [-5080.66143151664,38.31909446319202,-4554.535939311792],
            [-5080.660000000171,38.31908257481115,-4554.539999999986],
            [-5080.661600048746,38.31909474745734,-4554.535926005626],
        ];
        let lower=receiver(lane,23054).tri;
        let upper=receiver(spoke,1606).tri;
        assert_eq!(upper.points[2],upper.points[0]);
        assert!(bands(&lower,1,lane,&upper,2,spoke).is_none());
        let pieces=full_street_step(&lower,1,lane,&upper,2,spoke).unwrap();
        assert!(pieces.iter().any(|c|c.area().abs()>0.));
        for corner in [0,2] {
            for axis in 0..3 {
                let mut gap=spoke;
                gap[corner][axis]+=1e-8;
                assert!(full_street_step(&lower,1,lane,&receiver(gap,1606).tri,2,gap).is_none());
            }
        }
        let mut same_side=spoke;
        same_side[1]=lane[0];
        assert!(full_street_step(&lower,1,lane,&receiver(same_side,1606).tri,2,same_side).is_none());
    }
    #[test]
    fn actual_tram_51_67_concave_cast_retains_two_interior_triangles() {
        let a = [
            [-4420.820113949507,0.,-3836.642257468882],
            [-4420.996684974817,0.,-3837.292927620307],
            [-4420.868363959816,0.,-3836.6320743930514],
        ];
        let mut b = [
            [-4422.631990961933,0.,-3836.471216689377],
            [-4420.906615969582,0.,-3836.829072243346],
            [-4420.90692375194,0.,-3836.830657322492],
        ];
        let coarse=receiver(a,1963).tri;
        let fine=receiver(b,5929).tri;
        let [left,right]=bands_overlapping(&coarse,1,a,&fine,1,b).unwrap();
        assert_eq!((left.len,right.len),(3,3));
        assert!(left.area()*right.area()>0.);
        assert_eq!(left.points[0],right.points[0]);
        assert_eq!(left.points[2],right.points[1]);
        b[1][0]+=1e-6;
        assert!(bands_overlapping(&coarse,1,a,&fine,1,b).is_none());
    }
    #[test]
    fn cached_mask_rejects_replaced_source_and_polls_cancellation() {
        let mut meter=Meter{limits:super::super::Limits::default(),work:0,bytes:0,cancelled:&||false};
        let mut cache=Cache::new(1,&mut meter).unwrap();
        let mut c=Cell::empty(None);
        for p in [[0.,0.,0.],[1.,0.,0.],[0.,1e-10,0.]] { c.push(p).unwrap(); }
        let t=receiver([[0.,0.,0.],[1.,0.,0.],[0.,0.,1.]],1).tri;
        let first=near_mask(&[c],&[t],&mut cache,&mut meter).unwrap().unwrap();
        assert_ne!(first,0);
        assert_eq!(near_mask(&[c],&[t],&mut cache,&mut meter),Ok(Some(first)));
        for source_code in [0,5] {
            let other=GroundTriangle{source_code,..t};
            assert_eq!(near_mask(&[c],&[other],&mut cache,&mut meter),Err(super::super::Error::Foreign));
        }
        meter.cancelled=&||true;
        assert_eq!(near_mask(&[c],&[t],&mut cache,&mut meter),Err(super::super::Error::Cancelled));
    }
    #[test]
    fn lazy_scratch_pays_each_initialization_and_cancellation_keeps_it_unreadable(){
        let mut meter=Meter{limits:super::super::Limits::default(),work:0,bytes:0,cancelled:&||false};
        let mut cache=Cache::new(32,&mut meter).unwrap();
        for key in [0,63,64,127,128,9215]{assert!(!cache.absent(key,&mut meter).unwrap());}
        let start=meter.work;cache.remember_absent(0,&mut meter).unwrap();
        assert_eq!(meter.work-start,5,"three valid-mask words plus one data word and its valid bit");
        for key in [63,64,127,128,9215]{cache.remember_absent(key,&mut meter).unwrap();}
        for key in [0,63,64,127,128,9215]{assert!(cache.absent(key,&mut meter).unwrap());}
        for key in [1,62,65,126,129,9214]{assert!(!cache.absent(key,&mut meter).unwrap());}
        assert_eq!(cache.absent(9216,&mut meter),Err(super::super::Error::Invalid));
        let t=GroundTriangle{points:[[0.,0.,0.],[1.,0.,0.],[0.,0.,1.]],order:7,source_code:1};
        let calls=std::cell::Cell::new(0);let cancel=||{calls.set(calls.get()+1);calls.get()==3};
        meter.cancelled=&cancel;
        assert!(matches!(cache.source(&t,0,&|t|Ok(Some(t.points)),&mut meter),Err(super::super::Error::Cancelled)));
        assert!(cache.rows[0].key.is_none(),"cancelled fields must not acquire a readable key");
        meter.cancelled=&||false;
        assert_eq!(cache.source(&t,0,&|t|Ok(Some(t.points)),&mut meter).unwrap(),Some(t.points));
        assert_eq!(cache.source(&GroundTriangle{order:8,..t},0,&|t|Ok(Some(t.points)),&mut meter),Err(super::super::Error::Foreign));
        let mut cache=Cache::new(32,&mut meter).unwrap();calls.set(0);meter.cancelled=&cancel;
        assert_eq!(cache.remember_absent(9215,&mut meter),Err(super::super::Error::Cancelled));
        meter.cancelled=&||false;
        assert!(!cache.absent(9215,&mut meter).unwrap());
        cache.remember_absent(9215,&mut meter).unwrap();assert!(cache.absent(9215,&mut meter).unwrap());
    }
    #[test]
    fn cached_edges_preserve_exact_side_tests_and_pay_cold_and_reused_work() {
        let t=GroundTriangle{points:[[-3738.343505859375,11.,-2321.09716796875],[-3736.192138671875,11.,-2316.31103515625],[-3736.126220703125,11.,-2316.339599609375]],order:7,source_code:1};
        let original=|centre:[f64;2],e:usize|{
            let a=t.points[e];let b=t.points[(e+1)%3];
            let radius=[a[0],a[2],b[0],b[2]].into_iter().map(|v|super::super::ulp(v as f32)).fold(0.,f64::max)*2.;
            let dx=b[0]-a[0];let dz=b[2]-a[2];
            cross([dx,dz],[centre[0]-a[0],centre[1]-a[2]]).abs()<=radius*(dx.abs()+dz.abs())
                &&(0..2).all(|k|{let j=k*2;centre[k]>=a[j].min(b[j])-radius&&centre[k]<=a[j].max(b[j])+radius})
        };
        let mut meter=Meter{limits:super::super::Limits::default(),work:0,bytes:0,cancelled:&||false};
        let mut cache=Cache::new(40,&mut meter).unwrap();assert_eq!(cache.rows.len(),32);assert_eq!(meter.work,35,"only row keys and cache headers are initialized");assert_eq!(meter.bytes,0,"memo stays in the existing paid stack allowance");
        for e in 0..3{let p=t.points[e];let centre=[p[0],p[2]];let at=meter.work;
            assert_eq!(cache.near(centre,&t,0,e,&mut meter).unwrap(),original(centre,e));assert_eq!(meter.work-at,if e==0{20}else{14});
            let at=meter.work;assert_eq!(cache.near(centre,&t,0,e,&mut meter).unwrap(),original(centre,e));assert_eq!(meter.work-at,6);
            for centre in [[centre[0]+0.0001,centre[1]-0.0001],[-3000.,-2000.]]{let at=meter.work;
                assert_eq!(cache.near(centre,&t,0,e,&mut meter).unwrap(),original(centre,e));assert_eq!(meter.work-at,6);}
            let at=meter.work;assert_eq!(cache.near(centre,&t,32,e,&mut meter).unwrap(),original(centre,e));assert_eq!(meter.work-at,14);
        }
        let calls=std::cell::Cell::new(0);let proof=|t:&GroundTriangle|{calls.set(calls.get()+1);Ok(Some(t.points))};
        let at=meter.work;assert_eq!(cache.source(&t,0,&proof,&mut meter).unwrap(),Some(t.points));assert_eq!(meter.work-at,11);
        let at=meter.work;assert_eq!(cache.source(&t,0,&proof,&mut meter).unwrap(),Some(t.points));assert_eq!(meter.work-at,3);assert_eq!(calls.get(),1);
        let other=GroundTriangle{order:39,points:t.points.map(|p|[p[0]+100.,p[1],p[2]]),..t};
        assert_eq!(cache.source(&other,1,&proof,&mut meter).unwrap(),Some(other.points));
        assert_eq!(cache.source(&t,0,&proof,&mut meter).unwrap(),Some(t.points));assert_eq!(calls.get(),2);
        assert_eq!(cache.source(&GroundTriangle{source_code:2,..t},0,&proof,&mut meter),Err(super::super::Error::Foreign));
        assert_eq!(cache.source(&t,40,&proof,&mut meter),Err(super::super::Error::Foreign));
        assert_eq!(cache.near([t.points[0][0],t.points[0][2]],&t,32,0,&mut meter).unwrap(),original([t.points[0][0],t.points[0][2]],0));
        meter.cancelled=&||true;assert_eq!(cache.near([0.,0.],&t,0,0,&mut meter),Err(super::super::Error::Cancelled));
        let mut meter=Meter{limits:super::super::Limits{work:1,..Default::default()},work:0,bytes:0,cancelled:&||false};
        assert!(Cache::for_uncovered(&[Cell::empty(Some(0))],&mut None,40,&mut meter).unwrap().is_none());assert_eq!(meter.work,1);
        let mut meter=Meter{limits:super::super::Limits{bytes:10000,..Default::default()},work:0,bytes:0,cancelled:&||false};
        let mut partial=Cache::new(100,&mut meter).unwrap();assert!(partial.rows.len()<other.order as usize);assert_eq!(meter.bytes,0);
        let at=calls.get();for _ in 0..2{assert_eq!(partial.source(&other,39,&proof,&mut meter).unwrap(),Some(other.points));}assert_eq!(calls.get()-at,2,"valid uncached tail still executes the complete Source lookup");
    }
    #[test]
    fn actual_auto_road_partial_edges_keep_exact_common_cast_band() {
        // Exact R25852_61 producer XY; grade heights are deliberately flattened
        // only for this interval-math case. The real World-role/plane proof is
        // exercised by actual_praha_auto_rail_receiver.
        let a = receiver(
            [
                [-4114.764999999999, 0., -2404.005],
                [-4114.897499999999, 0., -2407.3975],
                [-4114.876564417176, 0., -2406.8077147238796],
            ],
            0,
        );
        let b = receiver(
            [
                [-4114.893773913503, 0., -2407.304374068358],
                [-4114.955614035218, 0., -2408.885438599819],
                [-4114.804422827005, 0., -2405.0143731367166],
            ],
            1,
        );
        let w =
            bands_overlapping(&a.tri, 0, a.source.unwrap(), &b.tri, 1, b.source.unwrap()).unwrap();
        let mut c = Cell::empty(None);
        for p in [
            [-4114.807931711126, -2405.1020769343672, 0.],
            [-4114.807627873178, -2405.1020893688196, 0.],
            [
                -4114.807922059318,
                -2405.1096129421053,
                0.052080688631466136,
            ],
            [-4114.808225130198, -2405.1095997229627, 0.05207504846389886],
        ] {
            c.push(p).unwrap();
        }
        assert!(w.iter().any(|w| w.len >= 3 && contains(w, &c)));
        let mut gap = b;
        gap.source.as_mut().unwrap()[1][0] += 1e-5;
        gap.tri.points = gap.source.unwrap().map(|p| p.map(|v| f64::from(v as f32)));
        assert!(
            bands_overlapping(
                &a.tri,
                0,
                a.source.unwrap(),
                &gap.tri,
                1,
                gap.source.unwrap()
            )
            .is_none(),
            "actual Source hole is not a cast seam"
        );
        let mut outside = c;
        for p in &mut outside.points[..outside.len] {
            p[1] -= 10.;
        }
        assert!(
            !w.iter().any(|w| w.len >= 3 && contains(w, &outside)),
            "overlap certificate escaped its finite interval"
        );
    }
    #[test]
    fn crossing_cast_edges_keep_two_exact_lobes_and_refuse_real_gaps() {
        let coarse = receiver(
            [
                [-3643.1623736971305, 13.74851788079793, -1974.296254295581],
                [-3643.4496674008738, 13.712815384648671, -1982.3891436478175],
                [-3644.58451146519, 13.675740088443721, -1982.4126197354155],
            ],
            0,
        );
        let fine = receiver(
            [
                [-3643.273512180783, 13.734706505077055, -1977.4269579596591],
                [-3643.220888813403, 13.741246103915397, -1975.9445896236898],
                [-3642.6945074703035, 13.76329447455392, -1974.4428567594923],
            ],
            1,
        );
        let band = bands(
            &coarse.tri,
            0,
            coarse.source.unwrap(),
            &fine.tri,
            0,
            fine.source.unwrap(),
        )
        .unwrap();
        assert_eq!(band.map(|b| b.len), [3, 3]);
        let mut c = Cell::empty(None);
        for p in [
            [-3643.2638699259583, -1977.1553272889855, 0.],
            [-3643.263818295707, -1977.1553377276964, 0.],
            [-3643.2658127572417, -1977.2116650320665, 0.386085300634772],
            [-3643.2658699193676, -1977.2116542061824, 0.3860902773823787],
        ] {
            c.push(p).unwrap();
        }
        assert_eq!(band.iter().filter(|w| contains(w, &c)).count(), 1);
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let mut cells = [c];
        assert_eq!(
            check(&mut cells, &[coarse, fine], &mut meter).unwrap(),
            (1, c.area().abs())
        );
        assert_eq!(cells[0].points, c.points);
        assert_eq!(cells[0].len, c.len);
        // Each separate lobe is valid; a hull spanning both is never used.
        for lobe in band {
            let mut cells = [lobe];
            assert_eq!(
                check(&mut cells, &[coarse, fine], &mut meter).unwrap(),
                (1, lobe.area().abs())
            );
        }
        let mut gap = fine;
        gap.source.as_mut().unwrap()[0][0] += 1e-5;
        assert!(cast_matches(&gap.tri, gap.source.unwrap()));
        let mut height = fine;
        height.source = Some(height.source.unwrap().map(|mut p| {
            p[1] += 0.01;
            p
        }));
        height.tri.points = height
            .source
            .unwrap()
            .map(|p| p.map(|v| f64::from(v as f32)));
        let mut missing = fine;
        missing.source = None;
        for pair in [[coarse, gap], [coarse, height], [coarse, missing]] {
            let mut cells = [c];
            assert_eq!(check(&mut cells, &pair, &mut meter).unwrap(), (0, 0.));
        }
        let mut outside = c;
        for p in &mut outside.points[..outside.len] {
            p[0] += 1.;
        }
        assert_eq!(
            check(&mut [outside], &[coarse, fine], &mut meter).unwrap(),
            (0, 0.)
        );
        let straight = receiver([[0., 5., 0.], [2., 5., 2.], [0., 5., 2.]], 0);
        let parallel = receiver([[0.5, 5., 0.5], [1., 5., 1.], [1., 5., 0.]], 1);
        assert!(
            bands(
                &straight.tri,
                0,
                straight.source.unwrap(),
                &parallel.tri,
                0,
                parallel.source.unwrap()
            )
            .is_none()
        );
        let beyond = receiver([[3., 5., 3.], [4., 5., 4.], [4., 5., 3.]], 1);
        assert!(
            bands(
                &straight.tri,
                0,
                straight.source.unwrap(),
                &beyond.tri,
                0,
                beyond.source.unwrap()
            )
            .is_none()
        );
    }
    #[test]
    fn authored_curb_step_keeps_both_real_planes_and_refuses_false_closures() {
        let a = [
            [-3744.1870440416496, 11.433556552487467, -2624.43122107343],
            [-3746.9545916041634, 11.432928014061273, -2624.5367700512775],
            [-3744.197407782828, 11.433991325523168, -2624.323521075105],
        ];
        let b = [
            [-3746.954591604163, 11.312928014061272, -2624.5367700512775],
            [-3748.323872287625, 11.321019313472533, -2622.5112277164803],
            [-3745.445095828949, 11.313510153034759, -2624.420021060474],
        ];
        let top = receiver(a, 0);
        let road = receiver(b, 1);
        let wall = [
            [-3748.16, 11.31164442022652, -2624.63],
            [-3748.16, 11.431644420226519, -2624.63],
            [-3744.4966666666664, 11.313875915952428, -2624.346666666667],
            [-3744.4966666666664, 11.433875915952427, -2624.346666666667],
        ];
        let x = [wall[0], wall[2], wall[3]];
        let y = [wall[0], wall[3], wall[1]];
        assert_eq!(quad(x, y), Some(wall));
        assert!(quad(x, x).is_none());
        let mut c = Cell::empty(None);
        for p in [
            [-3745.689479588615, -2624.4388565311224, 0.9196583794665878],
            [-3745.6894707553074, -2624.438953777428, 0.9196544823071896],
            [-3745.786921858041, -2624.4464958179656, 0.24082739068045508],
            [-3745.7869320770374, -2624.446406222527, 0.24081659537190173],
        ] {
            c.push(p).unwrap();
        }
        let w = step_wedge(&top.tri, 1, a, &road.tri, 2, b, wall).unwrap();
        assert!(w.iter().any(|w| w.len >= 3 && contains(w, &c)));
        // The ordinary equal-height certificate must still refuse this join.
        assert!(bands(&top.tri, 1, a, &road.tri, 2, b).is_none());
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let mut cells = Vec::with_capacity(super::super::MAX_CELLS);
        cells.push(c);
        partition(&mut cells, 0, 0, 1, a, 1, &mut meter).unwrap();
        assert_eq!(cells.len(), 2);
        assert!((cells.iter().map(|c| c.area().abs()).sum::<f64>() - c.area().abs()).abs() < 1e-13);
        let anchor = c.points[0];
        let v = c.points[1];
        let q = c.points[2];
        let den = cross(
            [v[0] - anchor[0], v[1] - anchor[1]],
            [q[0] - anchor[0], q[1] - anchor[1]],
        );
        for piece in &cells {
            for &p in &piece.points[..piece.len] {
                let u = cross(
                    [p[0] - anchor[0], p[1] - anchor[1]],
                    [q[0] - anchor[0], q[1] - anchor[1]],
                ) / den;
                let v = cross(
                    [v[0] - anchor[0], v[1] - anchor[1]],
                    [p[0] - anchor[0], p[1] - anchor[1]],
                ) / den;
                let expected =
                    anchor[2] + u * (c.points[1][2] - anchor[2]) + v * (q[2] - anchor[2]);
                assert!((p[2] - expected).abs() < 2e-8);
                let floor = if piece.winner == Some(0) {
                    &top.tri
                } else {
                    &road.tri
                };
                let h = super::super::plane(floor, p);
                assert!(h.is_finite());
                let sign = side(a[1], a[2], [p[0], 0., p[1]]) * side(a[1], a[2], a[0]);
                assert!(if piece.winner == Some(0) {
                    sign >= -1e-9
                } else {
                    sign <= 1e-9
                });
            }
        }
        for bad in [
            wall.map(|mut p| {
                p[0] += 1.;
                p
            }),
            wall.map(|mut p| {
                p[1] += 1.;
                p
            }),
            {
                let mut p = wall;
                p[1][1] += 0.01;
                p[3][1] += 0.01;
                p
            },
            [wall[0], wall[1], wall[0], wall[1]],
        ] {
            assert!(step_wedge(&top.tri, 1, a, &road.tri, 2, b, bad).is_none());
        }
        let mut gap = b;
        gap[2][0] += 1e-5;
        assert!(cast_matches(&road.tri, gap));
        assert!(step_wedge(&top.tri, 1, a, &road.tri, 2, gap, wall).is_none());
        // A genuine source step without the authored wall remains unsupported.
        let mut original = [c];
        assert_eq!(
            check(&mut original, &[top, road], &mut meter).unwrap(),
            (0, 0.)
        );
    }
    #[test]
    fn one_sided_cast_partition_preserves_original_cell_and_never_retains_empty_half() {
        let a = [[0., 1., 0.], [2., 1., 0.], [0., 1., 1.]];
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        for (z, winner) in [(0.01, 0), (-0.02, 1)] {
            let mut c = Cell::empty(None);
            for p in [[0.2, z, 0.2], [0.8, z, 0.8], [0.2, z + 0.001, 0.2]] {
                c.push(p).unwrap();
            }
            let mut cells = Vec::with_capacity(super::super::MAX_CELLS);
            cells.push(c);
            partition(&mut cells, 0, 0, 1, a, 0, &mut meter).unwrap();
            assert_eq!(cells.len(), 1);
            assert_eq!(cells[0].winner, Some(winner));
            assert_eq!(cells[0].points, c.points);
            assert_eq!(cells[0].len, c.len);
        }
        meter.cancelled = &|| true;
        let mut c = Cell::empty(None);
        for p in [[0.2, 0.01, 0.2], [0.8, 0.01, 0.8], [0.2, 0.02, 0.2]] {
            c.push(p).unwrap();
        }
        assert_eq!(
            partition(&mut vec![c], 0, 0, 1, a, 0, &mut meter),
            Err(super::super::Error::Cancelled)
        );
    }
    #[derive(Clone, Copy)]
    struct Receiver {
        tri: GroundTriangle,
        source: Option<[[f64; 3]; 3]>,
    }
    fn receiver(points: [[f64; 3]; 3], order: u32) -> Receiver {
        Receiver {
            tri: GroundTriangle {
                points: points.map(|p| p.map(|v| f64::from(v as f32))),
                source_code: order + 1,
                order,
            },
            source: Some(points),
        }
    }
    fn check(
        cells: &mut [Cell],
        pair: &[Receiver; 2],
        meter: &mut Meter<'_>,
    ) -> Result<(usize, f64)> {
        let candidates=pair.map(|r|r.tri);
        let source=|t:&GroundTriangle|Ok(pair[t.order as usize].source);
        let mut reference=cells.to_vec();let mut reference_meter=Meter{limits:super::super::Limits::default(),work:0,bytes:0,cancelled:&||false};
        let mut reference_cache=Cache::new(pair.len(),&mut reference_meter)?;
        let expected=repair_scan::<false>(&mut reference,&candidates,&source,&mut reference_cache,&mut reference_meter)?;
        let result=repair(
            cells,
            &candidates,
            &source,
            &mut Cache::new(pair.len(),meter)?,
            meter,
        );
        if let Ok(actual)=result{assert_eq!(actual,expected);for (a,b) in cells.iter().zip(&reference){assert_eq!(a.len,b.len);assert_eq!(a.winner,b.winner);assert_eq!(a.points.map(|p|p.map(f64::to_bits)),b.points.map(|p|p.map(f64::to_bits)),"near-edge list preserves the original ordered scan exactly");}}
        result
    }
    #[test]
    fn captured_source_adjacency_preserves_every_fragment_and_refuses_unowned_gaps() {
        // Actual53_61 first failed footprint, with both fine endpoints inside
        // the coarse edge. The original XYZ segments coincide before f32.
        let coarse = receiver(
            [
                [-3973.5208628613473, 8.877656656219798, -2416.323633507661],
                [-3968.392542158083, 8.790873792765746, -2405.2784826972256],
                [-3968.5228127671658, 8.749286700113588, -2410.632604730548],
            ],
            0,
        );
        let fine = receiver(
            [
                [-3970.6712813891027, 8.829435249229872, -2410.186330688918],
                [-3972.4108054609956, 8.858871957411951, -2413.932840867232],
                [-3974.4611293761614, 8.851102306948496, -2414.7531883210677],
            ],
            1,
        );
        let mut cell = Cell::empty(None);
        for p in [
            [-3971.0420927596183, -2410.984715072758, 0.],
            [-3971.0418975734688, -2410.9847230424216, 0.],
            [-3971.050153286929, -2411.0025043674705, 0.1260026385164211],
            [-3971.050347783213, -2411.0024949453314, 0.125992341536023],
        ] {
            cell.push(p).unwrap();
        }
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let mut cells = [cell];
        let result = check(&mut cells, &[coarse, fine], &mut meter).unwrap();
        assert_eq!(result, (1, cell.area().abs()));
        assert_eq!(cells[0].winner, Some(0));
        assert_eq!(cells[0].points, cell.points);
        assert_eq!(cells[0].len, cell.len);
        let mut missing = coarse;
        missing.source = None;
        let mut gap = fine;
        gap.source.as_mut().unwrap()[0][0] += 1e-5;
        // This real source gap fits inside the SAME final-f32 coordinate cell.
        assert!(cast_matches(&gap.tri, gap.source.unwrap()));
        let mut height = fine;
        height.source.as_mut().unwrap()[0][1] += 0.01;
        height.tri.points = height
            .source
            .unwrap()
            .map(|p| p.map(|v| f64::from(v as f32)));
        for pair in [[missing, fine], [coarse, gap], [coarse, height]] {
            let mut cells = [cell];
            assert_eq!(check(&mut cells, &pair, &mut meter).unwrap(), (0, 0.));
            assert!(matches!(
                super::super::finish_cells(&mut cells.to_vec(), 0., false, 0, cell.area().abs()),
                Err(super::super::Error::Uncovered { .. })
            ));
        }
        let mut cells = [cell];
        meter.limits.work = meter.work;
        assert_eq!(
            check(&mut cells, &[coarse, fine], &mut meter),
            Err(super::super::Error::Limit)
        );
    }
    #[test]
    fn shared_source_endpoint_retains_independent_clip_arithmetic() {
        let coarse = receiver(
            [
                [-4114.887352289877, 13.533609657497566, -2406.2236013746638],
                [-4114.802672553291, 13.181936367045475, -2404.74952271258],
                [-4114.859527965365, 13.52963636127943, -2406.239732986929],
            ],
            0,
        );
        let fine = receiver(
            [
                [-4114.797503624018, 13.17950439453125, -2404.7449217975127],
                [-4114.822829664833, 13.305207438545976, -2405.2778512151003],
                [-4114.802672553291, 13.181936367045598, -2404.7495227125805],
            ],
            1,
        );
        let mut cell = Cell::empty(None);
        for p in [
            [-4114.821530991389, -2405.245559009809, 1.],
            [-4114.8215879841755, -2405.2455566774006, 1.],
            [-4114.821306381475, -2405.2381476132327, 0.9480706761870256],
            [-4114.8212502343, -2405.238149761753, 0.948069631512515],
        ] {
            cell.push(p).unwrap();
        }
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let mut cells = [cell];
        assert_eq!(
            check(&mut cells, &[coarse, fine], &mut meter).unwrap(),
            (1, cell.area().abs())
        );
        assert_eq!(cells[0].points, cell.points);
        let cancel = || true;
        meter.cancelled = &cancel;
        assert_eq!(
            check(&mut [cell], &[coarse, fine], &mut meter),
            Err(super::super::Error::Cancelled)
        );
    }
    #[test]
    fn shared_final_endpoint_does_not_create_a_tiny_reversed_wedge_end() {
        let coarse = receiver(
            [
                [-3773.4455542839705, 13.389999389648438, -2418.13089875639],
                [-3773.523638566135, 13.35998096924179, -2420.071331751932],
                [-3773.4641963943714, 13.383018469685018, -2418.5827480037296],
            ],
            0,
        );
        let fine = receiver(
            [
                [-3773.493241373725, 13.372141982428847, -2419.286742979487],
                [-3773.464196394374, 13.383018469684028, -2418.582748003794],
                [-3773.4923114059975, 13.37212217209724, -2419.286819677856],
            ],
            1,
        );
        let mut cell = Cell::empty(None);
        for p in [
            [-3773.4816006377278, -2419.017584093382, 0.],
            [-3773.4815128202463, -2419.0175870221333, 0.],
            [-3773.4826608785565, -2419.046274364416, 0.19932341058343248],
            [-3773.482754849976, -2419.0462801978924, 0.1993856346485581],
        ] {
            cell.push(p).unwrap();
        }
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let mut cells = [cell];
        assert_eq!(
            check(&mut cells, &[coarse, fine], &mut meter).unwrap(),
            (1, cell.area().abs())
        );
        assert_eq!(cells[0].points, cell.points);
    }
}
