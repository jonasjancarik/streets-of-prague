//! Authenticated actual Tile.passages production bank. All publication is cold;
//! this module owns no actor, clock, moving collider or alternate ground.
use crate::{AssetSource,MapIndex,asset_hash::sha256,bounded::World,streaming::TileId};
use anyhow::{Context,Result,ensure};
use serde::Deserialize;
use std::{collections::BTreeMap,io::Read,mem::size_of,sync::Arc};
mod descriptor;
mod upstream;
mod surveyed;
mod packed;
mod streamed;
// Previously qualified banks still authenticate against their exact producer.
// Same v5 encoding, with the crossing survey included in the authenticated tile.
pub const RUST_PRODUCER: &str = "c32d88c681018f4fb1917d952afa7df9620f7848d04369f1f2d027cc609797a0";
const DEC23_DIGEST: &str = "075a246d4af258d615de8c2c7671e900064497d8697cc2ab68ee3a46e423950a";
const STATION_CROSSINGS_DIGEST: &str = "086ac837535688e9146c9be4faa2a7e9d873b50274a12ce5898cfd2d7cdbabf6";
const CROSSING_DIGEST: &str = "3476de90b48d19b2000095668193d550cf1ad19d1e0cf72014b5ead9f696ce75";
const V1_DIGEST: &str = "bd4d860d0472111206c938ff5c127fcb52e87b53cf315c8ecf98ae28d6746aaa";
mod render;
mod ground;
/// Where the map's ways into Můstek end inside the houses. `sop-metro` stands these stairs on
/// the pavement in front, so the short ways to them would only be blind openings.
const METRO_DOORS:[[f64;2];10]=[
    [-3060.37,2695.99],[-3046.78,2688.2],[-2965.89,2715.96],[-2970.16,2757.12],[-2987.4,2775.59],
    [-3032.63,2772.61],[-3039.37,2761.94],[-2850.79,2474.52],[-2790.62,2561.25],[-2794.9,2583.5],
];
/// The ways that only lead to these doors: joined pieces under 10 m in all, all of them close by.
fn blind(paths:&[Path])->Vec<bool>{
    let far=|a:[f64;2],b:[f64;2]|(a[0]-b[0]).hypot(a[1]-b[1]);
    let mut group=(0..paths.len()).collect::<Vec<_>>();
    for i in 0..paths.len(){for j in 0..i{
        if group[i]!=group[j]&&paths[i].pts.iter().any(|a|paths[j].pts.iter().any(|b|far(*a,*b)<0.3)){
            let (from,to)=(group[i],group[j]);
            for g in &mut group{if *g==from{*g=to;}}
        }
    }}
    let of=|g:usize|paths.iter().zip(&group).filter(move|(_,k)|**k==g).map(|(p,_)|p);
    group.iter().map(|&g|{
        of(g).flat_map(|p|p.pts.windows(2)).map(|p|far(p[0],p[1])).sum::<f64>()<10.
            &&METRO_DOORS.iter().any(|d|of(g).flat_map(|p|&p.pts).all(|p|far(*p,*d)<10.))
    }).collect()
}
/// Chodov's shopping centre: 850,000 ceiling faces, more than a tile can hold.
/// scripts/rust-thin-passages.mjs left 28,000, within 3 cm of them.
#[cfg(not(target_arch="wasm32"))]
const THINNED_TILE:TileId=TileId(76,39);
#[cfg(not(target_arch="wasm32"))]
const THINNED_FROM:&str="b508c0b08147c0c7a4ceb6cb14bca5cfba9d9ccc7326c7b5a09f61e74bac9300";
#[cfg(not(target_arch="wasm32"))]
const THINNED:&[u8]=include_bytes!("../../../assets/passages-e0af0444/tiles/76_39.passages.bin.gz");
#[cfg(target_arch="wasm32")]
const THINNED:&[u8]=&[];
pub const PACKED_LIMIT:usize=40*1024*1024;
pub const ENCODED_LIMIT:usize=4*1024*1024;
pub const DECODED_LIMIT:usize=16*1024*1024;
pub const RETAINED_LIMIT:usize=16*1024*1024;
#[derive(Deserialize)]
pub struct Path {pub pts:Vec<[f64;2]>,pub w:f64}
#[derive(Deserialize)]
pub struct Edit {pub parent:u32,pub vertices:Vec<[f64;5]>}
#[derive(Deserialize)]
pub struct Lining {
    pub position:Vec<f64>,pub color:Vec<f64>,pub uv:Vec<f64>,pub finish:Vec<f64>,
    #[serde(rename="portalPosition")]pub portal_position:Vec<f64>,
    #[serde(rename="portalColor")]pub portal_color:Vec<f64>,
}
#[derive(Deserialize)]
pub struct Prepared {
    #[serde(default)] packed:Option<packed::Packed>,
    #[serde(skip)]artifact:[u8;32],
    format:String,source_digest:String,pub tile:[i32;2],pub r#box:[f64;4],
    index_sha256:String,pub input_hashes:BTreeMap<String,String>,
    #[serde(default)] pub(crate) sections:Vec<crate::osm_buildings::passages::Section>,
    pub ipr_triangles:usize,pub raw_passages:Vec<Path>,pub edits:Vec<Edit>,
    pub ground_samples:Vec<[f64;3]>,pub lining:Option<Lining>,
}
#[derive(Default)]
pub struct State {
    // Capture identity at fetch, before support verification can quarantine
    // or drop a bank. Identity alone never grants passage access.
    pub(crate) fetched_artifact: Option<[u8;32]>,
    pub prepared:Option<Arc<Prepared>>,pending_ground:Option<Arc<Prepared>>,needed_ground:Vec<TileId>,required_ground:Vec<TileId>,pub error:Option<String>,pub declared:usize}
impl State {
    pub fn from_fetch(result:Result<Option<Arc<Prepared>>>,declared:usize)->Self{match result{Ok(prepared)=>Self{fetched_artifact:prepared.as_ref().map(|p|p.artifact()),prepared,error:None,declared,..Default::default()},Err(e)=>Self{error:Some(format!("{e:#}")),declared,..Default::default()}}}
    /// Gives up the ways through petrol stations' roofs, which stand open (fuel_canopies.rs):
    /// the cuts in those triangles and the walls that lined them.
    pub(crate) fn leave_out(&mut self,raised:&std::collections::BTreeSet<u32>,canopies:&[crate::fuel_canopies::Canopy]){
        let Some(p)=self.prepared.as_mut().and_then(Arc::get_mut)else{return;};
        let under=|x:f64,y:f64|canopies.iter().any(|c|c.holds([x,y])||c.edge([x,y])<0.4);
        p.edits.retain(|e|!raised.contains(&e.parent));
        p.sections.retain(|s|{let[x,y]=s.middle();!under(x,y)});
        if let Some(l)=&mut p.lining{l.leave_out(&under);}
    }
    /// Closes the blind ways to the metro: gives the walls back what these cut out of them.
    pub(crate) fn close_metro_doors(&mut self,ipr:&[u8])->Result<()>{
        let near=|b:[f64;4]|METRO_DOORS.iter().any(|d|d[0]>b[0]-10.&&d[1]>b[1]-10.&&d[0]<b[2]+10.&&d[1]<b[3]+10.);
        let Some(p)=self.prepared.as_mut().filter(|p|near(p.r#box)&&p.packed.is_none()).and_then(Arc::get_mut)else{return Ok(());};
        let blind=blind(&p.raw_passages);
        if !blind.contains(&true){return Ok(());}
        ensure!(ipr.len()>=8+18*p.ipr_triangles,"metro doors: original IPR");
        let mut gone=Vec::new();let mut kept=Vec::new();
        for (path,blind) in std::mem::take(&mut p.raw_passages).into_iter().zip(blind){if blind{gone.push(path);}else{kept.push(path);}}
        p.raw_passages=kept;
        let on=|x:f64,y:f64,more:f64|gone.iter().any(|path|path.pts.windows(2).any(|s|{
            let d=[s[1][0]-s[0][0],s[1][1]-s[0][1]];let q=[x-s[0][0],y-s[0][1]];
            let t=((q[0]*d[0]+q[1]*d[1])/(d[0]*d[0]+d[1]*d[1]).max(1e-9)).clamp(0.,1.);
            (q[0]-t*d[0]).hypot(q[1]-t*d[1])<if more>0.{path.w/2.+more}else{0.05}
        }));
        let (closed,open):(Vec<_>,Vec<_>)=std::mem::take(&mut p.sections).into_iter().partition(|s|{let[x,y]=s.middle();on(x,y,0.)});
        p.sections=open;
        let corner=[p.r#box[0],p.r#box[1]];
        for mut e in std::mem::take(&mut p.edits){
            let at=8+18*e.parent as usize;
            let tri=std::array::from_fn(|v|{let word=|i|f64::from(i16::from_le_bytes([ipr[at+v*6+i],ipr[at+v*6+i+1]]))/100.;[corner[0]+word(0),corner[1]+word(4),word(2)]});
            if closed.iter().any(|s|crate::osm_buildings::reopen::near(s,tri)){
                let Some(vertices)=crate::osm_buildings::reopen::cut(&p.sections,tri)? else{continue;};
                e.vertices=vertices;
            }
            p.edits.push(e);
        }
        if let Some(l)=&mut p.lining{l.leave_out(&|x,y|on(x,y,1.));}
        Ok(())
    }
    pub fn pending_ground_neighbors(&self)->&[TileId]{&self.needed_ground}
    pub fn required_ground_neighbors(&self)->&[TileId]{&self.required_ground}
    pub fn retained_bytes(&self)->usize{self.prepared.as_ref().or(self.pending_ground.as_ref()).map_or(0,|p|p.retained_bytes()+2*size_of::<usize>())+(self.needed_ground.capacity()+self.required_ground.capacity())*size_of::<TileId>()+self.error.as_ref().map_or(0,String::capacity)}
    pub fn status(&self)->serde_json::Value{serde_json::json!({"declared":self.declared,"ready":self.declared==0||self.prepared.is_some(),"scope":if self.prepared.is_some(){"actual_source_passages"}else{"coarse_blocked"},"error":self.error,"needed_ground_tiles":self.needed_ground,"required_ground_tiles":self.required_ground,"parents":self.prepared.as_ref().map_or(0,|p|p.edits.len()),"lining_triangles":self.prepared.as_ref().map_or(0,|p|p.lining_counts().0),"bytes":self.retained_bytes()})}
    pub(crate) fn verify(&mut self,world:&World,raw:Option<&[u8]>,coverage:&[crate::native_wires::Coverage]){
        if let Some(p)=self.prepared.take(){
            let result=(||->Result<(Vec<TileId>,Vec<TileId>)>{let neighbors=p.ground_check(world,coverage)?;if raw.is_none()&&p.ipr_triangles==0&&p.edits.is_empty()&&world.tiles[0].metadata.ipr.is_none()&&matches!(p.format.as_str(),"source_passages_v4"|"source_passages_v5"){return Ok(neighbors);}let raw=raw.context("passage original IPR source required")?;ensure!(raw.len()>=8+18*p.ipr_triangles,"passage raw source count");
                for e in &p.edits{let t=e.parent as usize;let points=std::array::from_fn(|v|{let at=8+t*18+v*6;let word=|i|f64::from(i16::from_le_bytes([raw[at+i],raw[at+i+1]]))/100.;[p.r#box[0]+word(0),p.r#box[1]+word(4),word(2)]});p.cut(e.parent,points,|_|Ok(()))?;}Ok(neighbors)})();
            match result{Ok((required,missing))=>{self.required_ground=required;if missing.is_empty(){self.prepared=Some(p);}else{self.needed_ground=missing;self.pending_ground=Some(p);self.error=Some("actual compatible neighboring ground coverage pending".into());}},Err(e)=>self.error=Some(format!("{e:#}"))}
        }
    }
}
impl Lining {
    fn leave_out(&mut self,under:&dyn Fn(f64,f64)->bool){
        fn keep(all:&mut Vec<f64>,each:usize,wanted:&[bool]){let mut i=0;all.retain(|_|{i+=1;wanted[(i-1)/each]});}
        let wanted=|position:&[f64]|position.as_chunks::<9>().0.iter().map(|t|!under((t[0]+t[3]+t[6])/3.,-(t[2]+t[5]+t[8])/3.)).collect::<Vec<_>>();
        let walls=wanted(&self.position);
        for(all,each)in[(&mut self.position,9),(&mut self.color,9),(&mut self.uv,6),(&mut self.finish,3)]{keep(all,each,&walls);}
        let portals=wanted(&self.portal_position);
        for all in[&mut self.portal_position,&mut self.portal_color]{keep(all,9,&portals);}
    }
}
fn hex(bytes:&[u8])->String{sha256(bytes).iter().map(|b|format!("{b:02x}")).collect()}
impl Prepared {
    pub fn decode(encoded:&[u8],index:&MapIndex,id:TileId)->Result<Arc<Self>>{
        ensure!(encoded.len()<=ENCODED_LIMIT,"passage encoded credit");
        let mut bytes=Vec::new();flate2::read::GzDecoder::new(encoded).take((DECODED_LIMIT+1)as u64).read_to_end(&mut bytes)?;
        ensure!(bytes.len()<=DECODED_LIMIT,"passage decoded credit");
        let mut result:Self=serde_json::from_slice(&bytes)?;result.artifact=sha256(encoded);
        let producer = match result.format.as_str() {
            "source_passages_v1" => result.source_digest == V1_DIGEST
                && !result.input_hashes.contains_key("landmarks.json"),
            "source_passages_v5" => matches!(result.source_digest.as_str(), RUST_PRODUCER | streamed::UPSTREAM_DIGEST | CROSSING_DIGEST | STATION_CROSSINGS_DIGEST | DEC23_DIGEST)
                && result.input_hashes.contains_key("landmarks.json"),
            "source_passages_v4" => result.source_digest == surveyed::UPSTREAM_DIGEST
                && result.input_hashes.contains_key("landmarks.json"),
            "source_passages_v3" => result.source_digest == upstream::UPSTREAM_DIGEST
                && result.input_hashes.contains_key("landmarks.json"),
            "source_passages_v2" => result.source_digest == descriptor::SOURCE_DIGEST
                && result.input_hashes.contains_key("landmarks.json"),
            _ => false,
        };
        ensure!(producer && result.tile == [id.0,id.1],"actual passage producer/tile");
        let x=f64::from(id.0)*index.tile-index.origin[0];let y=f64::from(id.1)*index.tile-index.origin[1];
        ensure!(result.r#box.into_iter().zip([x,y,(x+index.tile).min(index.size[0]-index.origin[0]),(y+index.tile).min(index.size[1]-index.origin[1])]).all(|(a,b)|(a-b).abs()<0.02),"passage map frame");
        ensure!(result.input_hashes.len()<=64&&result.input_hashes.get("index.json")==Some(&result.index_sha256)&&result.ipr_triangles<=262144,"passage input category bound");
        ensure!(result.sections.len()<=16384&&result.sections.iter().all(|s|s.valid()),"passage section bounds");
        ensure!(result.raw_passages.len()<=4096&&result.raw_passages.iter().map(|p|p.pts.len()).sum::<usize>()<=131072,"passage path bound");
        for p in &result.raw_passages{ensure!(p.w.is_finite()&&p.w>0.5&&p.w<=16.&&p.pts.iter().flatten().all(|n|n.is_finite()&&n.abs()<1e6),"finite Source passage strip");}
        let mut previous=None;let mut cut=0;
        for e in &result.edits{
            ensure!((e.parent as usize)<result.ipr_triangles&&previous.is_none_or(|p|p<e.parent)&&e.vertices.len().is_multiple_of(3),"stable original passage parent");
            previous=Some(e.parent);cut+=e.vertices.len()/3;
            ensure!(cut<=262144&&e.vertices.iter().flatten().all(|n|n.is_finite()&&n.abs()<1e6),"passage cut geometry bound");
            for v in &e.vertices{ensure!(v[3]>=-1e-6&&v[4]>=-1e-6&&v[3]+v[4]<=1.+1e-6,"passage original triangle weights");}
        }
        ensure!(result.ground_samples.len()<=65536&&result.ground_samples.iter().flatten().all(|n|n.is_finite()&&n.abs()<1e6),"passage actual support samples");
        if let Some(p)=&result.packed{ensure!(result.format=="source_passages_v5"&&result.lining.is_none()&&result.ground_samples.is_empty(),"mixed passage representations");p.validate()?;}
        if let Some(l)=&result.lining{
            let n=l.position.len()/3;ensure!(l.position.len().is_multiple_of(9)&&n<=262144*3&&l.color.len()==n*3&&l.uv.len()==n*2&&l.finish.len()==n&&l.portal_position.len().is_multiple_of(9)&&l.portal_position.len()<=262144*9&&l.portal_color.len()==l.portal_position.len(),"actual lining attributes");
            ensure!(l.position.iter().chain(&l.color).chain(&l.uv).chain(&l.finish).chain(&l.portal_position).chain(&l.portal_color).all(|n|n.is_finite()&&n.abs()<1e6),"finite passage lining");
            ensure!(l.finish.iter().all(|n|n.fract()==0.&&(0. ..=24.).contains(n)),"Source lining finish");
            for f in l.finish.as_chunks::<3>().0{ensure!(f.iter().all(|v|*v==f[0]),"one actual lining finish per triangle");}
        }
        ensure!(result.retained_bytes()<=RETAINED_LIMIT,"passage retained credit");Ok(Arc::new(result))
    }
    pub fn retained_bytes(&self)->usize{
        size_of::<Self>()+self.packed_bytes()+self.packed.as_ref().map_or(0,|p|p.digest.capacity()+packed::SCRATCH)+self.format.capacity()+self.source_digest.capacity()+self.index_sha256.capacity()+self.input_hashes.iter().map(|(k,v)|k.capacity()+v.capacity()+128).sum::<usize>()+
        self.sections.capacity()*size_of::<crate::osm_buildings::passages::Section>()+self.raw_passages.capacity()*size_of::<Path>()+self.raw_passages.iter().map(|p|p.pts.capacity()*16).sum::<usize>()+self.edits.capacity()*size_of::<Edit>()+self.edits.iter().map(|e|e.vertices.capacity()*40).sum::<usize>()+self.ground_samples.capacity()*24+
        self.lining.as_ref().map_or(0,|l|(l.position.capacity()+l.color.capacity()+l.uv.capacity()+l.finish.capacity()+l.portal_position.capacity()+l.portal_color.capacity())*8)
    }
    pub fn artifact(&self)->[u8;32]{self.artifact}
    pub fn affects(&self,parent:u32)->bool{self.edits.binary_search_by_key(&parent,|e|e.parent).is_ok()}
    /// Validate the f64 Source result against the original SOURCE triangle,
    /// before any Float32 display conversion. This never reads a display Mesh.
    pub fn cut(&self,parent:u32,points:[[f64;3];3],mut emit:impl FnMut([[f64;3];3])->Result<()>)->Result<()>{
        let Ok(at)=self.edits.binary_search_by_key(&parent,|e|e.parent)else{return emit(points);};
        for tri in self.edits[at].vertices.as_chunks::<3>().0{
            let mut out=[[0.;3];3];for(v,p)in tri.iter().zip(&mut out){for k in 0..3{p[k]=points[0][k]+v[3]*(points[1][k]-points[0][k])+v[4]*(points[2][k]-points[0][k]);ensure!((p[k]-v[k]).abs()<1e-6,"passage source parent/weighted point mismatch");}}
            emit(out)?;
        }Ok(())
    }
    pub fn verify_ground(&self,world:&World)->Result<()>{
        ensure!(self.ground_check(world,&[])?.1.is_empty(),"passage requires actual compatible neighboring ground coverage before publication");Ok(())
    }
}
/// Same actual AssetSource/map scope as the tile. Missing assets are an explicit
/// blocked/coarse scope; failures never publish only the raster half.
pub async fn fetch(source:&impl AssetSource,index:&MapIndex,id:TileId,metadata:&[u8])->Result<Option<Arc<Prepared>>>{
    #[derive(Deserialize)]struct Declared{#[serde(default)]passages:Vec<serde::de::IgnoredAny>}
    let declared:Declared=serde_json::from_slice(&crate::unpack(metadata)?)?;
    ensure!(declared.passages.len()<=4096,"actual passage count bound");
    if declared.passages.is_empty(){return Ok(None);}
    let key=format!("tiles/{}_{}.passages.json.gz",id.0,id.1);
    let Some(encoded)=source.read_optional(&key).await?else{return Ok(None);};
    // Upgrade only the original, byte-identical Prague banks. The new
    // producer still authenticates every map dependency below.
    let bytes:&[u8]=match (id,hex(&encoded).as_str()){
        (TileId(49,62),"04d6313f938d751da12ff9ef3ca3d1fe5f35593e9e90f1087c0492948110730c")=>include_bytes!("../../../assets/passages-e0af0444/tiles/49_62.passages.json.gz"),
        (TileId(51,62),"7489cfe49fdc51011066cdbcd19158e2c8ad2340890c4e510990fbe55ce48759")=>include_bytes!("../../../assets/passages-e0af0444/tiles/51_62.passages.json.gz"),
        (TileId(64,51),"fb1bf44fe7efd34d76e298ee2d0f9c1fe9a039167c0445955b035724e3bfbd63")=>include_bytes!("../../../assets/passages-e0af0444/tiles/64_51.passages.json.gz"),
        (TileId(64,52),"8e83b4dc85fb6ffff572e5e0e0185f5cdda344b997227e89462ffcbbe45a0c34")=>include_bytes!("../../../assets/passages-e0af0444/tiles/64_52.passages.json.gz"),
        #[cfg(not(target_arch="wasm32"))]
        (THINNED_TILE,THINNED_FROM)=>include_bytes!("../../../assets/passages-e0af0444/tiles/76_39.passages.json.gz"),
        _=>&encoded,
    };
    let mut prepared=Prepared::decode(bytes,index,id)?;let mut total=0usize;
    for(path,expected)in &prepared.input_hashes{
        ensure!(path=="index.json"||path=="landmarks.json"||(path.starts_with("tiles/")&&!path.contains("..")&&path.bytes().all(|b|b.is_ascii_alphanumeric()||b"/_-.".contains(&b))),"passage source path scope");
        let bytes=if path==&format!("tiles/{}_{}.json",id.0,id.1){metadata.to_vec()}else{source.read(path).await.with_context(||format!("passage dependency {path}"))?};
        total=total.checked_add(bytes.len()).context("passage dependency byte overflow")?;ensure!(total<=64*1024*1024,"passage dependency read credit");
        ensure!(hex(&bytes)==*expected,"actual passage dependency hash mismatch: {path}");
        if path=="index.json"{let a=MapIndex::decode(&bytes)?;ensure!(a.format==index.format&&a.area==index.area&&a.built==index.built&&a.size==index.size&&a.origin==index.origin&&a.bbox_wgs84==index.bbox_wgs84&&a.tile==index.tile&&a.cols==index.cols&&a.rows==index.rows&&a.tiles==index.tiles&&a.ipr_ref==index.ipr_ref&&a.gzip==index.gzip&&a.terrain.n==index.terrain.n&&a.terrain.step==index.terrain.step&&a.terrain.unit==index.terrain.unit&&a.terrain.structures==index.terrain.structures&&match(&a.tin,&index.tin){(None,None)=>true,(Some(a),Some(b))=>a.format==b.format&&a.tiles==b.tiles,_=>false},"passage source index differs from actual map owner");}
    }
    if let Some(p)=Arc::get_mut(&mut prepared).context("passage fetch ownership")?.packed.as_mut(){
        #[cfg(not(target_arch="wasm32"))]
        let thinned=id==THINNED_TILE&&hex(&encoded)==THINNED_FROM;
        #[cfg(target_arch="wasm32")]
        let thinned=false;
        let bytes=if thinned{THINNED.to_vec()}else{source.read(&format!("tiles/{}_{}.passages.bin.gz",id.0,id.1)).await?};
        ensure!(bytes.len()==p.bytes&&bytes.capacity()<=crate::MAX_ASSET_BYTES&&hex(&bytes)==p.digest,"passage stream identity");
        p.data=bytes;
    }
    Ok(Some(prepared))
}
#[cfg(test)]
#[test]
fn only_the_short_ways_to_the_metro_doors_are_blind(){
    let way=|pts:&[[f64;2]]|Path{pts:pts.to_vec(),w:3.};
    let paths=[
        way(&[[-2971.84,2754.41],[-2969.28,2752.32],[-2968.3,2751.52]]), // to E6
        way(&[[-3004.36,2682.8],[-3006.81,2684.17]]), // short, but not at any of the doors
        way(&[[-2865.54,2490.51],[-2888.71,2457.04]]), // an arcade
        way(&[[-2849.19,2470.8],[-2851.98,2472.56]]),way(&[[-2851.98,2472.56],[-2870.,2490.]]), // a short piece of a long way
    ];
    assert_eq!(blind(&paths),[true,false,false,false,false]);
}
