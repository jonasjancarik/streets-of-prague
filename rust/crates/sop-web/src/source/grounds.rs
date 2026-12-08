//! Genuine CPU-only Worlds for actual traffic support. The builder is shared;
//! no alternate terrain, Cache ticket or uncharged residency is invented.
use super::*;
use sop_world::bounded::World;
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub(crate) struct Key{pub tile:TileId,pub epoch:u64,pub serial:u64}
struct Donor{key:Key,input:[u8;32],source:Weak<TileSources>,world:Arc<World>,loan:TemporaryCpu}
pub(crate) struct State{
    map:Weak<MapIndex>,maximum:usize,wanted:Vec<TileId>,current:Vec<Donor>,epoch:u64,serial:u64,
    pub wait:Option<&'static str>,pub error:Option<String>,order:Option<Arc<support::Order>>,_tables:TemporaryCpu,
}
impl State{
    pub fn new(cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,epoch:u64,order:Option<&Arc<support::Order>>)->Result<Self>{
        ensure!(epoch!=0&&(index.area=="ujezd"&&index.tiles.len()==25||index.area=="praha"&&order.is_some_and(|o|o.owns(cache,index))),"actual browser traffic ground domain");
        let maximum=index.tiles.len();
        let capacity=if order.is_some(){0}else{maximum};
        let tables=cache.reserve_temporary_cpu(std::mem::size_of::<Self>()+capacity*(std::mem::size_of::<TileId>()+std::mem::size_of::<Donor>())).context("traffic ground table prepayment")?;
        let mut wanted=Vec::new();wanted.try_reserve_exact(capacity)?;
        let mut current=Vec::new();current.try_reserve_exact(capacity)?;
        Ok(Self{map:Arc::downgrade(index),maximum,wanted,current,epoch,serial:0,wait:None,error:None,order:order.cloned(),_tables:tables})
    }
    /// Replace the COMPLETE actual actor/current chosen-cursor support union.
    /// It is bounded by the authenticated map, never by a nearest-N policy.
    pub fn plan(&mut self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,coverage:&Coverage,regions:impl IntoIterator<Item=Result<[[f64;2];2]>>)->Result<()>{
        ensure!(self.map.ptr_eq(&Arc::downgrade(index)),"traffic ground same map");
        if self.order.is_some(){return self.plan_local(cache,index,regions);}
        self.wanted.clear();
        for b in regions{
            let b=b?;
            ensure!(b.iter().flatten().all(|v|v.is_finite())&&(0..2).all(|a|b[0][a]<=b[1][a]),"actual traffic support region");
            // Test the real bounded map's half-open tile bounds. At the Source
            // perimeter, an absent corner does not discard an indexed centre.
            for tile in index.tile_ids(){
                let a=index.tile_bounds(tile).context("actual traffic tile bounds")?;
                if b[1][0]<a[0]||b[1][1]<a[1]||b[0][0]>=a[2]||b[0][1]>=a[3]||!coverage.contains_tile(tile)||self.wanted.contains(&tile){continue;}
                ensure!(self.wanted.len()<self.maximum,"complete traffic donor union");self.wanted.push(tile);
            }
        }
        self.current.retain(|d|self.wanted.contains(&d.key.tile));
        Ok(())
    }
    fn plan_local(&mut self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,regions:impl IntoIterator<Item=Result<[[f64;2];2]>>)->Result<()>{
        let order=self.order.as_ref().context("actual ordered traffic support")?;
        ensure!(order.owns(cache,index),"traffic support same Cache/index order");
        let mut keys=support::Keys::new(cache)?;
        for bounds in regions{for tile in order.intersections(index,bounds?)?{keys.push(cache,tile,self.maximum)?;}}
        if self.wanted==keys.values{return Ok(());}
        let capacity=keys.values.capacity();
        ensure!(self.current.iter().filter(|d|keys.values.contains(&d.key.tile)).count()<=capacity,"traffic support complete retained donor room");
        let bytes=std::mem::size_of::<Self>().checked_add(capacity.checked_mul(std::mem::size_of::<TileId>()+std::mem::size_of::<Donor>()).context("traffic support table storage")?).context("traffic support table quote")?;
        let extra=bytes.checked_sub(keys.loan.bytes()).context("traffic support staged key ownership")?;
        let mut tables=cache.reserve_temporary_cpu(extra).context("traffic support old/new donor tables prepayment")?;
        let mut current=Vec::new();current.try_reserve_exact(capacity)?;
        ensure!(current.capacity()==capacity,"traffic support exact donor capacity");
        let paid=keys.loan.bytes();keys.loan.move_bytes_to(&mut tables,paid)?;
        // All fallible preparation ended. Move the real surviving donors; drop
        // old vector storage before its old permit, without a duplicate World.
        let wanted=std::mem::take(&mut keys.values);
        for donor in self.current.drain(..){if wanted.contains(&donor.key.tile){current.push(donor);}}
        let old=std::mem::replace(&mut self.wanted,wanted);drop(old);
        let old=std::mem::replace(&mut self.current,current);drop(old);
        let old=std::mem::replace(&mut self._tables,tables);drop(old);
        Ok(())
    }
    pub fn wanted(&self,tile:TileId)->bool{self.wanted.contains(&tile)}
    pub fn current(&self,key:Key)->bool{key.epoch==self.epoch&&self.wanted.contains(&key.tile)}
    pub(super) fn worker_current(&self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,key:Key)->bool{
        self.current(key)&&key.serial==self.serial&&self.map.ptr_eq(&Arc::downgrade(index))&&cache.owns_temporary_cpu(&self._tables)
    }
    /// Synchronous, no active Source job: all readers borrow this State or keep
    /// Weak Worlds. Reclaim only a sufficient, preflighted set of sole-strong
    /// owners already superseded by the exact resident Source input. Escaped Weak
    /// handles also retain the Arc allocation, so they cannot refund. An alias,
    /// Collision-only page or missing member never supplies future credit.
    pub fn release_resident_duplicates(&mut self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,sources:&Arc<TileSources>,coverage:&Coverage,request:Key,bytes:usize)->Option<TemporaryCpu>{
        if !self.current(request)||request.serial!=self.serial{return None;}
        self.release_duplicates(cache,index,sources,coverage,bytes)
    }
    /// Existing required page constructor, not a fabricated Ground key.
    #[allow(clippy::too_many_arguments,reason="Exact Page ticket/epoch, source/map/provider and same-Cache ownership are independent witnesses")]
    pub(super) fn release_resident_duplicates_for_page(&mut self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,sources:&Arc<TileSources>,coverage:&Coverage,ticket:sop_world::streaming::Ticket,epoch:u64,bytes:usize)->Option<TemporaryCpu>{
        if epoch!=self.epoch||!cache.resident(ticket.tile).is_some_and(|r|r.ticket==ticket&&r.readiness==sop_world::streaming::Readiness::Queued&&(r.required()||r.cpu_required())){return None;}
        self.release_duplicates(cache,index,sources,coverage,bytes)
    }
    fn release_duplicates(&mut self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,sources:&Arc<TileSources>,coverage:&Coverage,bytes:usize)->Option<TemporaryCpu>{
        if !self.map.ptr_eq(&Arc::downgrade(index))||!cache.owns_temporary_cpu(&self._tables)||!coverage.matches_index(index){return None;}
        if let Some(loan)=cache.reserve_temporary_cpu(bytes){return Some(loan);}
        let deficit=bytes.checked_sub(cache.cpu_headroom())?;
        let epoch=self.epoch;let wanted=&self.wanted;
        let redundant=|d:&Donor|{
            if d.key.epoch!=epoch||!wanted.contains(&d.key.tile)||!d.source.ptr_eq(&Arc::downgrade(sources))||!cache.owns_temporary_cpu(&d.loan)||Arc::strong_count(&d.world)!=1||Arc::weak_count(&d.world)!=0{return false;}
            resident_replaces(cache,index,sources,coverage,d)
        };
        let mut available=0usize;let mut through=None;
        for(i,d)in self.current.iter().enumerate(){if redundant(d){available=available.checked_add(d.loan.bytes())?;if available>=deficit{through=Some(i);break;}}}
        let through=through?; // Insufficient reclaim changes no current owner.
        let mut i=0;let mut ordinal=0;
        while ordinal<=through{
            ordinal+=1;
            if !redundant(&self.current[i]){i+=1;continue;}
            let Donor{key,input,source,world,loan}=self.current.remove(i);
            match Arc::try_unwrap(world){
                Ok(world)=>{drop(world);drop(loan);}
                Err(world)=>{self.current.insert(i,Donor{key,input,source,world,loan});return None;}
            }
        }
        // Donor declares World before loan: actual payload destruction precedes
        // refund. No await/callback/other Cache borrower crosses this commit.
        cache.reserve_temporary_cpu(bytes)
    }
    /// Invalidate only an obsolete borrowed Traffic proof. The caller retains
    /// its old key/accepted pixels; this never certifies rebuilt presentation.
    pub fn release_resident_weak(&self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,sources:&Arc<TileSources>,coverage:&Coverage,key:Key,weak:&mut Weak<World>)->bool{
        if !self.map.ptr_eq(&Arc::downgrade(index))||!cache.owns_temporary_cpu(&self._tables)||!coverage.matches_index(index)||!self.current(key){return false;}
        let Some(d)=self.current.iter().find(|d|d.key==key)else{return false;};
        if !weak.ptr_eq(&Arc::downgrade(&d.world))||!resident_replaces(cache,index,sources,coverage,d){return false;}
        *weak=Weak::new();true
    }
    pub fn next(&mut self,index:&Arc<MapIndex>,sources:&Arc<TileSources>,cache:&Cache<PreparedTile>)->Result<Option<Key>>{
        if self.error.is_some(){return Ok(None);}
        for &tile in &self.wanted{
            if cache.resident(tile).is_some_and(|r|r.payload.as_ref().is_some_and(|p|Arc::ptr_eq(&p.world.index,index)))||self.world(index,sources,tile).is_some(){continue;}
            self.serial=self.serial.checked_add(1).context("traffic donor request serial")?;
            return Ok(Some(Key{tile,epoch:self.epoch,serial:self.serial}));
        }Ok(None)
    }
    #[allow(clippy::too_many_arguments,reason="Complete source/map/epoch/input and same-Cache donor publication proof")]
    pub fn publish(&mut self,key:Key,index:&Arc<MapIndex>,sources:&Arc<TileSources>,world:Arc<World>,input:[u8;32],mut loan:TemporaryCpu,cache:&Cache<PreparedTile>)->Result<()>{
        ensure!(self.current(key)&&self.map.ptr_eq(&Arc::downgrade(index))&&Arc::ptr_eq(&world.index,index)&&world.tiles.len()==1&&world.tiles[0].metadata.i==key.tile.0&&world.tiles[0].metadata.j==key.tile.1,"traffic donor actual World identity");
        ensure!(world.source_roof_readiness().is_ready(),"traffic donor canonical roofs incomplete");
        ensure!(cache.owns_temporary_cpu(&loan),"traffic donor same Cache loan");
        let bytes=world.retained_bytes()?.checked_add(2*std::mem::size_of::<usize>()).context("traffic donor invoice")?;
        ensure!(bytes<=loan.bytes(),"traffic donor retained actual credit");loan.shrink_to(bytes)?;
        self.current.retain(|d|d.key.tile!=key.tile);
        ensure!(self.current.len()<self.maximum,"traffic donor map bound");
        self.current.push(Donor{key,input,source:Arc::downgrade(sources),world,loan});self.wait=None;Ok(())
    }
    /// This distinct key is NOT a normal Cache ticket. Weather/audio may borrow
    /// it with Weak<World>; neither an alias nor a residency pin is needed.
    pub fn world(&self,index:&Arc<MapIndex>,sources:&Arc<TileSources>,tile:TileId)->Option<(Key,&Arc<World>)>{
        self.current.iter().find(|d|self.current(d.key)&&d.key.tile==tile&&self.map.ptr_eq(&Arc::downgrade(index))&&Arc::ptr_eq(&d.world.index,index)&&d.source.ptr_eq(&Arc::downgrade(sources))).map(|d|(d.key,&d.world))
    }
    pub fn bytes(&self)->usize{self._tables.bytes()+self.current.iter().map(|d|d.loan.bytes()).sum::<usize>()}
    pub fn status(&self)->serde_json::Value{serde_json::json!({"epoch":self.epoch,"wanted":self.wanted,"capacity":self.maximum,"cpu_bytes":self.bytes(),"wait":self.wait,"error":self.error,"donors":self.current.iter().map(|d|serde_json::json!({"key":d.key,"input":d.input,"bytes":d.loan.bytes()})).collect::<Vec<_>>()})}
}

/// A CPU-only Source consumer may borrow its complete resident World before
/// page upload. This certifies neither Coarse pixels nor installed Scene IR.
/// The actual IR separately authenticates this exact World/input allocation.
pub(crate) fn resident_support<'a>(cache:&'a Cache<PreparedTile>,index:&Arc<MapIndex>,sources:&Arc<TileSources>,ticket:sop_world::streaming::Ticket)->Option<&'a World>{
    let r=cache.resident(ticket.tile)?;
    if r.ticket!=ticket||!r.cpu_required()||r.required()||!matches!(r.readiness,sop_world::streaming::Readiness::Collision|sop_world::streaming::Readiness::Coarse|sop_world::streaming::Readiness::Fine){return None;}
    let p=r.payload.as_ref()?;
    let w=&p.world;
    if !Arc::ptr_eq(&w.index,index)||!p.source_context.as_ref().is_some_and(|s|Arc::ptr_eq(s,sources))
        ||!w.source_ground||w.tiles.len()!=1||w.tiles[0].metadata.i!=ticket.tile.0||w.tiles[0].metadata.j!=ticket.tile.1
        ||!p.shell_requested||!matches!(&p.shell,Ok(Some(s)) if s.owns(index))||!w.source_roof_readiness().is_ready(){return None;}
    let ir=p.physics.as_ref().ok()?.as_ref()?;
    ir.check_world(index,w,ticket.tile,p.source_digest).ok()?;
    Some(w)
}
fn resident_replaces(cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,sources:&Arc<TileSources>,coverage:&Coverage,d:&Donor)->bool{
    let ground=sop_world::cache_ground::CacheGround{cache,index,coverage};
    if !d.source.ptr_eq(&Arc::downgrade(sources))||!cache.owns_temporary_cpu(&d.loan){return false;}
            let tile=d.key.tile;
            let Some(b)=index.tile_bounds(tile)else{return false;};
            let centre=[(b[0]+b[2])*0.5,(b[1]+b[3])*0.5];
            // CacheGround.ready depends only on covered tile, playable stage
            // and World/map identity. It is uniform throughout this tile.
            coverage.at(centre)==Some(tile)&&ground.ready(centre[0],centre[1])&&cache.resident(tile).is_some_and(|r|r.payload.as_ref().is_some_and(|p|
                p.source_digest==d.input&&p.source_context.as_ref().is_some_and(|s|Arc::ptr_eq(s,sources))
                &&Arc::ptr_eq(&d.world.index,index)&&Arc::ptr_eq(&p.world.index,index)&&p.world.source_ground
                &&p.world.tiles.len()==1&&p.world.tiles[0].metadata.i==tile.0&&p.world.tiles[0].metadata.j==tile.1
                &&(!p.shell_requested||matches!(&p.shell,Ok(Some(s)) if s.owns(index)))&&p.world.source_roof_readiness().is_ready()))
}
