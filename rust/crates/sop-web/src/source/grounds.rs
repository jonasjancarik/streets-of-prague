//! Genuine CPU-only Worlds for actual traffic support. The builder is shared;
//! no alternate terrain, Cache ticket or uncharged residency is invented.
use super::*;
use sop_world::bounded::World;
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub(crate) struct Key{pub tile:TileId,pub epoch:u64,pub serial:u64}
struct Donor{key:Key,input:[u8;32],source:Weak<TileSources>,world:Arc<World>,loan:TemporaryCpu}
pub(crate) struct State{
    map:Weak<MapIndex>,maximum:usize,wanted:Vec<TileId>,current:Vec<Donor>,epoch:u64,serial:u64,
    pub wait:Option<&'static str>,pub error:Option<String>,_tables:TemporaryCpu,
}
impl State{
    pub fn new(cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,epoch:u64)->Result<Self>{
        ensure!(epoch!=0&&index.area=="ujezd"&&index.tiles.len()==25,"actual browser traffic ground domain");
        let maximum=index.tiles.len();
        let tables=cache.reserve_temporary_cpu(std::mem::size_of::<Self>()+maximum*(std::mem::size_of::<TileId>()+std::mem::size_of::<Donor>())).context("traffic ground table prepayment")?;
        let mut wanted=Vec::new();wanted.try_reserve_exact(maximum)?;
        let mut current=Vec::new();current.try_reserve_exact(maximum)?;
        Ok(Self{map:Arc::downgrade(index),maximum,wanted,current,epoch,serial:0,wait:None,error:None,_tables:tables})
    }
    /// Replace the COMPLETE actual actor/current chosen-cursor support union.
    /// It is bounded by the authenticated map, never by a nearest-N policy.
    pub fn plan(&mut self,index:&Arc<MapIndex>,coverage:&Coverage,regions:impl IntoIterator<Item=Result<[[f64;2];2]>>)->Result<()>{
        ensure!(self.map.ptr_eq(&Arc::downgrade(index)),"traffic ground same map");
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
    pub fn wanted(&self,tile:TileId)->bool{self.wanted.contains(&tile)}
    pub fn current(&self,key:Key)->bool{key.epoch==self.epoch&&self.wanted.contains(&key.tile)}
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
