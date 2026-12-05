//! Same-map Source builtUp map, retained after World/GPU retirement. Compact
//!64x64 scalar pages are prepaid on the actual Cache before allocation.
use anyhow::{Context,Result,ensure};
use sop_world::{MapIndex,ambience_spatial::Beyond,built_up::Receipt,streaming::{Cache,TemporaryCpu,TileId},tile_job::PreparedTile};
use std::{mem::size_of,sync::{Arc,Weak}};
const SIDE:i32=64;const CELLS:usize=4096;const SEEN:usize=64;
const PAGE_BYTES:usize=CELLS*8+SEEN*8;
struct Page{key:TileId,values:Vec<f64>,seen:Vec<u64>,_charge:TemporaryCpu}
pub struct State{map:Weak<MapIndex>,pages:Vec<Page>,pending:Vec<Receipt>,_owner:TemporaryCpu,dirty:bool,navigation_revision:u64,known:usize,updates:u64,wait:Option<&'static str>}
impl State{
    pub fn new(index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,metadata_receipts:usize)->Result<Self>{
        let count=if let Some(c)=&index.countryside{
            let b=c.bounds();let t=index.tile;let o=index.origin;
            let lo=[((b[0]+o[0])/t).floor() as i32,((b[1]+o[1])/t).floor() as i32];
            let hi=[((b[2]+o[0])/t).ceil() as i32,((b[3]+o[1])/t).ceil() as i32];
            let x=i64::from(hi[0].div_euclid(SIDE))-i64::from(lo[0].div_euclid(SIDE))+1;
            let y=i64::from(hi[1].div_euclid(SIDE))-i64::from(lo[1].div_euclid(SIDE))+1;
            usize::try_from(x.checked_mul(y).context("built-up page domain overflow")?)?
        }else{0};
        Self::allocate(index,cache,count,cache.tile_limit().checked_add(cache.job_limit()).and_then(|n|n.checked_add(metadata_receipts)).context("built-up receipt staging count")?)
    }
    fn allocate(index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,count:usize,receipts:usize)->Result<Self>{
        let bytes=size_of::<Self>().checked_add(count.checked_mul(size_of::<Page>()).context("built-up page table")?).and_then(|b|b.checked_add(receipts.checked_mul(size_of::<Receipt>())?)).context("built-up map owner")?;
        let owner=cache.reserve_temporary_cpu(bytes).context("built-up actual Cache owner budget")?;
        let mut pages=Vec::new();pages.try_reserve_exact(count)?;ensure!(pages.capacity()==count,"built-up page table capacity");
        let mut pending=Vec::new();pending.try_reserve_exact(receipts)?;ensure!(pending.capacity()==receipts,"built-up receipt staging capacity");
        Ok(Self{map:Arc::downgrade(index),pages,pending,_owner:owner,dirty:true,navigation_revision:u64::MAX,known:0,updates:0,wait:None})
    }
    pub fn waiting(&self)->bool{!self.pending.is_empty()}
    pub fn changed(&mut self){self.dirty=true;}
    pub fn ready(&self,revision:u64)->bool{!self.dirty&&self.navigation_revision==revision}
    pub fn bytes(&self)->usize{self._owner.bytes()+self.pages.iter().map(|p|p._charge.bytes()).sum::<usize>()}
    fn set(&mut self,cache:&Cache<PreparedTile>,receipt:Receipt)->Result<bool>{
        let id=receipt.tile();let key=TileId(id.0.div_euclid(SIDE),id.1.div_euclid(SIDE));
        let at=match self.pages.binary_search_by_key(&key,|p|p.key){Ok(at)=>at,Err(at)=>{
            ensure!(self.pages.len()<self.pages.capacity(),"built-up authenticated page domain exhausted");
            let Some(charge)=cache.reserve_temporary_cpu(PAGE_BYTES)else{self.wait=Some("built_up_actual_cache_page");return Ok(false);};
            let mut values=Vec::new();values.try_reserve_exact(CELLS)?;values.resize(CELLS,0.);
            let mut seen=Vec::new();seen.try_reserve_exact(SEEN)?;seen.resize(SEEN,0u64);
            ensure!(values.capacity()==CELLS&&seen.capacity()==SEEN,"built-up exact page capacities");
            self.pages.insert(at,Page{key,values,seen,_charge:charge});at
        }};
        let cell=id.0.rem_euclid(SIDE) as usize*SIDE as usize+id.1.rem_euclid(SIDE) as usize;
        let page=&mut self.pages[at];if page.seen[cell/64]&(1u64<<(cell%64))==0{self.known+=1;page.seen[cell/64]|=1u64<<(cell%64);}
        page.values[cell]=receipt.fraction();self.updates=self.updates.saturating_add(1);Ok(true)
    }
    fn queue(&mut self,receipt:Receipt)->Result<()>{
        let id=receipt.tile();let key=TileId(id.0.div_euclid(SIDE),id.1.div_euclid(SIDE));
        if let Ok(at)=self.pages.binary_search_by_key(&key,|p|p.key){let cell=id.0.rem_euclid(SIDE)as usize*SIDE as usize+id.1.rem_euclid(SIDE)as usize;let page=&self.pages[at];
            if page.seen[cell/64]&(1u64<<(cell%64))!=0&&page.values[cell]==receipt.fraction(){return Ok(());}
        }
        match self.pending.binary_search_by_key(&id,|r|r.tile()){
            Ok(at)=>self.pending[at]=receipt,
            Err(at)=>{ensure!(self.pending.len()<self.pending.capacity(),"built-up current publication staging exhausted");self.pending.insert(at,receipt);}
        }Ok(())
    }
    pub fn refresh<'a>(&mut self,index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,revision:u64,metadata:impl IntoIterator<Item=(&'a Arc<MapIndex>,&'a Receipt)>)->Result<bool>{
        ensure!(std::ptr::eq(self.map.as_ptr(),Arc::as_ptr(index)),"built-up foreign map owner");
        if self.ready(revision){return Ok(true);}
        self.dirty=true;
        for p in cache.residents().filter_map(|r|r.payload.as_ref()){
            ensure!(Arc::ptr_eq(&p.world.index,index),"built-up foreign World publication");
            for receipt in &p.world.built_up{self.queue(*receipt)?;}
        }
        for(map,receipt)in metadata{ensure!(Arc::ptr_eq(map,index),"built-up foreign metadata map");self.queue(*receipt)?;}
        while let Some(receipt)=self.pending.first().copied(){if !self.set(cache,receipt)?{return Ok(false);}self.pending.remove(0);}
        self.navigation_revision=revision;self.dirty=false;self.wait=None;Ok(true)
    }
    pub fn at(&self,index:&Arc<MapIndex>,x:f64,y:f64)->Beyond{
        if !std::ptr::eq(self.map.as_ptr(),Arc::as_ptr(index))||![x,y].into_iter().all(f64::is_finite){return Beyond::Missing;}
        let i=((x+index.origin[0])/index.tile).floor();let j=((y+index.origin[1])/index.tile).floor();
        if i<i32::MIN as f64||i>i32::MAX as f64||j<i32::MIN as f64||j>i32::MAX as f64{return Beyond::Missing;}
        let id=TileId(i as i32,j as i32);let key=TileId(id.0.div_euclid(SIDE),id.1.div_euclid(SIDE));
        let Ok(at)=self.pages.binary_search_by_key(&key,|p|p.key)else{return Beyond::CheckedSourceAbsent;};
        let cell=id.0.rem_euclid(SIDE) as usize*SIDE as usize+id.1.rem_euclid(SIDE) as usize;
        let page=&self.pages[at];if page.seen[cell/64]&(1u64<<(cell%64))==0{Beyond::CheckedSourceAbsent}else{Beyond::BuiltUp(page.values[cell])}
    }
    pub fn status(&self,revision:u64)->serde_json::Value{serde_json::json!({"profile":"source_owned_building_area","known":self.known,"pending":self.pending.len(),"pending_capacity":self.pending.capacity(),"pages":self.pages.len(),"page_capacity":self.pages.capacity(),"bytes":self.bytes(),"updates":self.updates,"wait":self.wait,"ready":self.ready(revision)})}
}

#[cfg(test)]mod tests{
    use super::*;
    fn index()->Arc<MapIndex>{Arc::new(serde_json::from_value(serde_json::json!({"format":2,"area":"fixture","built":"real","size":[10,10],"origin":[0,0],"tile":10,"cols":1,"rows":1,"tiles":[[0,0]],"terrain":{"n":2,"step":10}})).unwrap())}
    #[test]fn same_map_scalar_survives_payload_retirement_and_refuses_unpaid_page()->Result<()>{
        let map=index();let cache=Cache::<PreparedTile>::new(Default::default())?;
        let initial=cache.counts().cpu_bytes;
        {
            let mut state=State::allocate(&map,&cache,2,2)?;
            let tile: sop_world::TileMetadata=serde_json::from_value(serde_json::json!({"i":-1,"j":0,"box":[-10,0,0,10],"buildings":[{"own":true,"rings":[[[-10,0],[0,0],[0,10],[-10,10]]]}]}))?;
            let receipt=Receipt::prepare(&map,&tile)?.unwrap();
            // All spare actual Cache credit is held by another owner: no page
            // allocation or classification may escape the refused reservation.
            let occupied=cache.reserve_temporary_cpu(cache.cpu_limit()-cache.counts().cpu_bytes).unwrap();
            assert!(!state.refresh(&map,&cache,0,std::iter::once((&map,&receipt)))?);assert_eq!(state.known,0);assert!(state.pages.is_empty());assert_eq!(state.pending.len(),1);
            drop(occupied);drop(tile);assert!(state.refresh(&map,&cache,0,std::iter::empty())?);assert!(state.pending.is_empty());
            assert!(matches!(state.at(&map,-5.,5.),Beyond::BuiltUp(v) if v==1.));
            assert!(matches!(state.at(&map,5.,5.),Beyond::CheckedSourceAbsent));
            state.changed();assert!(state.refresh(&map,&cache,0,std::iter::empty())?);
            assert!(!state.ready(1));assert!(state.refresh(&map,&cache,1,std::iter::once((&map,&receipt)))?);assert!(state.ready(1));
            assert!(matches!(state.at(&map,-5.,5.),Beyond::BuiltUp(v) if v==1.));
            let foreign=index();assert!(matches!(state.at(&foreign,-5.,5.),Beyond::Missing));assert!(state.refresh(&foreign,&cache,0,std::iter::empty()).is_err());
            assert_eq!(cache.counts().cpu_bytes-initial,state.bytes());
        }
        assert_eq!(cache.counts().cpu_bytes,initial);Ok(())
    }
}
