//! Paid original-index ordering for the existing CPU World/projection donors.
//! No geometry, ticket, actor, terrain sampler or additional worker lives here.
use super::*;
use std::mem::size_of;

pub(crate) struct Order{
    index:Arc<MapIndex>,
    entries:Vec<(TileId,usize)>,
    loan:TemporaryCpu,
}
impl Order{
    pub fn prepare(cache:&Cache<PreparedTile>,index:&Arc<MapIndex>)->Result<Option<Arc<Self>>>{
        if index.area!="praha"{return Ok(None);}
        ensure!(index.countryside.is_none()&&index.cols>0&&index.rows>0&&index.cols<=i32::MAX as u32&&index.rows<=i32::MAX as u32,"authored Praha support grid");
        let count=index.tile_ids().count();
        let bytes=size_of::<Self>().checked_add(2*size_of::<usize>()).and_then(|n|n.checked_add(count.checked_mul(size_of::<(TileId,usize)>())?)).context("Source order lookup quote")?;
        let loan=cache.reserve_temporary_cpu(bytes).context("Source original-order lookup prepayment")?;
        let mut entries=Vec::new();entries.try_reserve_exact(count)?;
        ensure!(entries.capacity()==count,"Source order exact paid capacity");
        entries.extend(index.tile_ids().enumerate().map(|(ordinal,tile)|(tile,ordinal)));
        entries.sort_unstable_by_key(|row|row.0);
        Ok(Some(Arc::new(Self{index:index.clone(),entries,loan})))
    }
    pub fn owns(&self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>)->bool{Arc::ptr_eq(&self.index,index)&&cache.owns_temporary_cpu(&self.loan)}
    pub fn bytes(&self)->usize{self.loan.bytes()}
    /// Enumerate only the actual intersecting grid rectangle, then select its
    /// next original authored occurrence. Small actor boxes need1..4 lookups;
    /// the760m arrest cohort is complete too, without a16-cell shortcut/cut.
    pub fn intersections<'a>(&'a self,index:&'a Arc<MapIndex>,bounds:[[f64;2];2])->Result<impl Iterator<Item=TileId>+'a>{
        ensure!(Arc::ptr_eq(&self.index,index),"Source support same original order owner");
        ensure!(bounds.iter().flatten().all(|v|v.is_finite())&&(0..2).all(|a|bounds[0][a]<=bounds[1][a]),"Source support actual finite bounds");
        let map=[-index.origin[0],-index.origin[1],index.size[0]-index.origin[0],index.size[1]-index.origin[1]];
        let intersects=(0..2).all(|a|bounds[1][a]>=map[a]&&bounds[0][a]<map[a+2]);
        let lo=std::array::from_fn::<_,2,_>(|a|((bounds[0][a]+index.origin[a])/index.tile).floor().max(0.).min(f64::from(if a==0{index.cols}else{index.rows})-1.) as i32);
        let hi=std::array::from_fn::<_,2,_>(|a|((bounds[1][a]+index.origin[a])/index.tile).floor().max(0.).min(f64::from(if a==0{index.cols}else{index.rows})-1.) as i32);
        let mut after=None;
        Ok(std::iter::from_fn(move||{
            if !intersects{return None;}
            let next=(lo[0]..=hi[0]).flat_map(|i|(lo[1]..=hi[1]).map(move|j|TileId(i,j)))
                .filter_map(|tile|{
                    let pos=self.entries.binary_search_by_key(&tile,|row|row.0).ok()?;
                    let ordinal=self.entries[pos].1;
                    if after.is_some_and(|last|ordinal<=last){return None;}
                    let a=self.index.tile_bounds(tile)?;
                    (bounds[1][0]>=a[0]&&bounds[1][1]>=a[1]&&bounds[0][0]<a[2]&&bounds[0][1]<a[3]).then_some((ordinal,tile))
                }).min_by_key(|row|row.0);
            next.map(|(ordinal,tile)|{after=Some(ordinal);tile})
        }))
    }
}

/// A temporary COMPLETE wanted union. Refusal drops only this uncommitted
/// staging; accepted donor keys/Worlds/table loans remain untouched.
pub(super) struct Keys{pub values:Vec<TileId>,pub loan:TemporaryCpu}
impl Keys{
    pub fn new(cache:&Cache<PreparedTile>)->Result<Self>{Ok(Self{values:Vec::new(),loan:cache.reserve_temporary_cpu(size_of::<Self>()).context("Source support key staging header")?})}
    pub fn push(&mut self,cache:&Cache<PreparedTile>,tile:TileId,maximum:usize)->Result<()>{
        if self.values.contains(&tile){return Ok(());}
        ensure!(self.values.len()<maximum,"complete Source support authored membership bound");
        if self.values.len()==self.values.capacity(){
            let capacity=self.values.capacity().max(1).checked_mul(2).context("Source support key capacity")?.min(maximum);
            let bytes=size_of::<Self>().checked_add(capacity.checked_mul(size_of::<TileId>()).context("Source support key storage")?).context("Source support key quote")?;
            let loan=cache.reserve_temporary_cpu(bytes).context("Source support old/new key storage prepayment")?;
            let mut values=Vec::new();values.try_reserve_exact(capacity)?;
            ensure!(values.capacity()==capacity,"Source support exact key capacity");values.extend_from_slice(&self.values);
            let old=std::mem::replace(&mut self.values,values);drop(old);
            let old=std::mem::replace(&mut self.loan,loan);drop(old);
        }
        self.values.push(tile);Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn actual_praha_local_support_keeps_authored_order_large_arrival_and_perimeter(){
        let index=Arc::new(MapIndex::decode(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../../public/data/praha_now/index.json"))).unwrap());
        let cache=Cache::<PreparedTile>::new(Budget{tiles:9,jobs:1,cpu_bytes:8*1024*1024,gpu_bytes:1}).unwrap();
        let order=Order::prepare(&cache,&index).unwrap().unwrap();
        let at=index.tile_bounds(TileId(51,65)).unwrap();let centre=[at[0]+125.,at[1]+125.];
        let large=[[centre[0]-380.,centre[1]-380.],[centre[0]+380.,centre[1]+380.]];
        let cases=[[[centre[0]-8.,centre[1]-8.],[centre[0]+8.,centre[1]+8.]],large,[[-index.origin[0]-5.,-index.origin[1]-5.],[-index.origin[0]+5.,-index.origin[1]+5.]]];
        for bounds in cases{
            let expected:Vec<_>=index.tile_ids().filter(|&tile|{let a=index.tile_bounds(tile).unwrap();bounds[1][0]>=a[0]&&bounds[1][1]>=a[1]&&bounds[0][0]<a[2]&&bounds[0][1]<a[3]}).collect();
            assert_eq!(order.intersections(&index,bounds).unwrap().collect::<Vec<_>>(),expected);
        }
        assert!(order.intersections(&index,large).unwrap().count()>16,"real760m cohort is complete");
        let foreign=Arc::new((*index).clone());assert!(order.intersections(&foreign,large).is_err());
        assert!(order.owns(&cache,&index));assert_eq!(cache.counts().cpu_bytes,order.bytes());
    }
    #[test]
    fn support_key_growth_refusal_preserves_the_complete_accepted_stage(){
        let limit=2*size_of::<Keys>()+2*size_of::<TileId>();
        let cache=Cache::<PreparedTile>::new(Budget{tiles:9,jobs:1,cpu_bytes:limit,gpu_bytes:1}).unwrap();
        let mut keys=Keys::new(&cache).unwrap();keys.push(&cache,TileId(1,1),16).unwrap();keys.push(&cache,TileId(1,2),16).unwrap();
        let before=cache.counts().cpu_bytes;
        assert!(keys.push(&cache,TileId(2,1),16).is_err());
        assert_eq!(keys.values,[TileId(1,1),TileId(1,2)]);assert_eq!(cache.counts().cpu_bytes,before);
        drop(keys);assert_eq!(cache.counts().cpu_bytes,0);
    }
}
