//! Bounded authenticated Source-generated countryside on the original map domain.
//! Ordinary tile consumers retain their one MapIndex/World/ticket authority.
pub mod archive;
pub mod vector;
pub mod geometry;
pub mod raw;
pub mod graph;
pub mod joins;
pub mod generator;
pub mod water;
pub mod make;
pub mod terrain;
pub mod places;
pub mod memory;
pub mod packet;
use crate::{MapIndex,asset_hash,streaming::{TileId,checked_bytes},validate_path};
use anyhow::{Result,ensure,Context};
use serde::Deserialize;
use std::{collections::BTreeMap,mem::size_of};
pub const MANIFEST_BYTES:usize=512*1024;
pub const RANGE_BYTES:usize=4*1024*1024;
pub const PREPARATION_BYTES:usize=16*1024*1024;
#[derive(Clone,Debug,Deserialize)]
pub struct File {pub path:String,pub bytes:usize,pub sha256:String}
impl File {
    pub fn check(&self,bytes:&[u8])->Result<()>{ensure!(bytes.len()==self.bytes&&hex(asset_hash::sha256(bytes))==self.sha256,"actual countryside input differs: {}",self.path);Ok(())}
    fn validate(&self)->Result<()>{validate_path(&self.path)?;ensure!(self.path.len()<=256&&self.bytes<=16*1024*1024&&digest(&self.sha256),"country file descriptor bound");Ok(())}
    fn heap_bytes(&self)->usize{self.path.capacity()+self.sha256.capacity()}
}
#[derive(Clone,Debug,Deserialize)]
pub struct Range {pub offset:u64,pub length:usize,pub sha256:String}
#[derive(Clone,Debug,Deserialize)]
pub struct Archive {pub bytes:u64,pub ranges:Vec<Range>}
#[derive(Clone,Debug,Deserialize)]
pub struct Base {pub area:String,pub index_sha256:String,pub index_bytes:usize}
#[derive(Clone,Debug,Deserialize)]
pub struct Tile {pub tile:[i32;2],pub r#box:[f64;4],pub partial:bool,pub json:File,pub heights:File}
#[derive(Clone,Debug,Deserialize)]
pub struct Recipe {
    pub version:u32,pub profile:String,pub sources:BTreeMap<String,String>,pub base:Base,
    pub archive:Archive,pub inputs:Vec<File>,pub elevation:Vec<File>,pub records:Vec<Tile>,
}
#[derive(Clone,Debug)]
pub struct Extent {recipe:Recipe,digest:[u8;32],size:[f64;2],bounds:[f64;4],dynamic:Option<Dynamic>}
#[derive(Clone,Debug)]
pub struct Dynamic {pub daily:Option<std::sync::Arc<archive::Daily>>,pub setup:generator::Setup,pub has_leaving:bool,pub archive_digest:[u8;32],pub domain:[f64;4]}
pub fn hex(bytes:[u8;32])->String{bytes.iter().map(|b|format!("{b:02x}")).collect()}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|c|c.is_ascii_digit()||(b'a'..=b'f').contains(&c))}
impl Extent {
    pub fn prepare(encoded:&[u8],raw_index:&[u8],index:&MapIndex)->Result<Self>{
        ensure!(encoded.len()<=MANIFEST_BYTES&&encoded.len()*16+RANGE_BYTES<=PREPARATION_BYTES,"country cold decode/range overlap");
        let recipe:Recipe=serde_json::from_slice(encoded).context("actual countryside manifest")?;
        let expected:BTreeMap<String,String>=serde_json::from_slice(include_bytes!("../../../assets/countryside-source-v1.json"))?;
        ensure!(recipe.version==1&&recipe.profile=="actual_source_country_corridor"&&recipe.sources==expected,"actual countryside Source producer differs");
        ensure!(recipe.records.len()<=256&&!recipe.records.is_empty()&&recipe.inputs.len()<=1024&&recipe.elevation.len()<=64,"country descriptor counts");
        ensure!(recipe.records.windows(2).all(|p|p[0].tile<p[1].tile),"country Source tile order");
        ensure!(recipe.archive.bytes>=127&&recipe.archive.ranges.len()<=1024&&!recipe.archive.ranges.is_empty(),"country archive descriptor");
        let mut range_bytes=0usize;
        for r in &recipe.archive.ranges {
            ensure!((1..=RANGE_BYTES).contains(&r.length)&&digest(&r.sha256)&&r.offset.checked_add(r.length as u64).is_some_and(|end|end<=recipe.archive.bytes),"country archive range bounds");
            range_bytes=range_bytes.checked_add(r.length).context("country range work overflow")?;
        }
        ensure!(range_bytes<=64*1024*1024,"country archive dependency work bound");
        for f in recipe.inputs.iter().chain(&recipe.elevation){f.validate()?;}
        let mut size=index.size;let mut bounds=[-index.origin[0],-index.origin[1],index.size[0]-index.origin[0],index.size[1]-index.origin[1]];let mut seen=std::collections::BTreeSet::new();
        for t in &recipe.records {
            ensure!(t.tile.into_iter().all(|n|n.unsigned_abs()<1_048_576),"country effective grid coordinate bound");
            ensure!(seen.insert(t.tile),"duplicate countryside tile");
            t.json.validate()?;t.heights.validate()?;
            ensure!(t.json.path==format!("tiles/{}_{}.json",t.tile[0],t.tile[1])&&t.heights.path==format!("tiles/{}_{}.height.bin{}",t.tile[0],t.tile[1],if index.gzip{".gz"}else{""}),"country ordinary file identity");
            let [i,j]=t.tile;let x=f64::from(i)*index.tile-index.origin[0];let y=f64::from(j)*index.tile-index.origin[1];
            ensure!(t.r#box.into_iter().zip([x,y,x+index.tile,y+index.tile]).all(|(a,b)|a.is_finite()&&(a-b).abs()<0.02),"country authored full tile bounds");
            let built=index.tiles.iter().any(|a|i64::from(a[0])==i64::from(i)&&i64::from(a[1])==i64::from(j));
            ensure!(built==t.partial,"country partial/original membership differs");
            if built{ensure!((i64::from(i)==i64::from(index.cols)-1&&index.size[0]<f64::from(index.cols)*index.tile-0.5)||(i64::from(j)==i64::from(index.rows)-1&&index.size[1]<f64::from(index.rows)*index.tile-0.5),"country cannot replace a complete city tile");}
            else{ensure!(i<0||j<0||i64::from(i)>=i64::from(index.cols)||i64::from(j)>=i64::from(index.rows),"country cannot fill an unexplained city hole");}
            for(a,end)in size.iter_mut().zip([x+index.tile+index.origin[0],y+index.tile+index.origin[1]]){*a=a.max(end);}
            bounds=[bounds[0].min(x),bounds[1].min(y),bounds[2].max(x+index.tile),bounds[3].max(y+index.tile)];
        }
        let result=Self{recipe,digest:asset_hash::sha256(encoded),size,bounds,dynamic:None};result.check_index(raw_index,index)?;
        ensure!(result.retained_bytes()?<=encoded.len()*16+size_of::<Self>(),"country actual retained descriptor envelope");Ok(result)
    }
    pub fn dynamic(raw_index:&[u8],index:&MapIndex,opened:&archive::Opened)->Result<Self>{
        let raw:serde_json::Value=serde_json::from_slice(&crate::unpack(raw_index)?)?;
        if index.area=="anywhere"{ensure!(index.is_source_anywhere()&&raw.get("rails").and_then(serde_json::Value::as_array).is_some_and(Vec::is_empty)&&raw.get("graphs")==Some(&serde_json::Value::Bool(true))&&raw.get("parkingInTiles")==Some(&serde_json::Value::Bool(true))&&raw["terrain"]["bare"].as_array().is_some_and(Vec::is_empty)&&raw["terrain"]["structures"].as_array().is_some_and(Vec::is_empty),"actual Source anywhere declaration differs");}
        let setup=generator::Setup{bbox:index.bbox_wgs84.context("country original Source projection absent")?,tile:index.tile,origin:index.origin,cols:index.cols,rows:index.rows,size:index.size,grid:[index.terrain.n as f64,index.terrain.step],lift:if index.is_source_anywhere(){150.}else{0.}};
        let bounds=generator::source_domain(&setup,opened.header(),&crate::geo::LocalProjection::new(setup.bbox)?)?;
        let sources=serde_json::from_slice(include_bytes!("../../../assets/countryside-source-v1.json"))?;
        let recipe=Recipe{version:1,profile:if opened.daily.is_some(){"source_protomaps_daily"}else{"actual_source_country_dynamic"}.to_owned(),sources,base:Base{area:index.area.clone(),index_sha256:hex(asset_hash::sha256(raw_index)),index_bytes:raw_index.len()},archive:Archive{bytes:opened.header().bytes,ranges:Vec::new()},inputs:Vec::new(),elevation:Vec::new(),records:Vec::new()};
        let size=[index.size[0].max(bounds[2]+index.origin[0]),index.size[1].max(bounds[3]+index.origin[1])];
        let dynamic=Some(Dynamic{daily:opened.daily.clone(),setup,has_leaving:raw.get("leaving").and_then(serde_json::Value::as_bool)==Some(true),archive_digest:opened.digest(),domain:bounds});
        let bounds=[bounds[0].min(-index.origin[0]),bounds[1].min(-index.origin[1]),bounds[2].max(index.size[0]-index.origin[0]),bounds[3].max(index.size[1]-index.origin[1])];
        let digest=asset_hash::sha256(&[raw_index, &opened.digest()].concat());Ok(Self{recipe,digest,size,bounds,dynamic})
    }
    pub fn dynamic_source(&self)->Option<&Dynamic>{self.dynamic.as_ref()}
    pub fn contains_tile(&self,id:TileId)->bool{
        if self.tile(id).is_some(){return true;}let Some(d)=&self.dynamic else{return false;};let s=&d.setup;
        if id.0>=0&&id.1>=0&&i64::from(id.0)<i64::from(s.cols)&&i64::from(id.1)<i64::from(s.rows){return false;}
        let b=self.full_bounds(id);b[0]>=d.domain[0]&&b[1]>=d.domain[1]&&b[2]<=d.domain[2]&&b[3]<=d.domain[3]
    }
    fn full_bounds(&self,id:TileId)->[f64;4]{let s=&self.dynamic.as_ref().unwrap().setup;[geometry::r2(f64::from(id.0)*s.tile-s.origin[0]),geometry::r2(f64::from(id.1)*s.tile-s.origin[1]),geometry::r2((f64::from(id.0)+1.)*s.tile-s.origin[0]),geometry::r2((f64::from(id.1)+1.)*s.tile-s.origin[1])]}
    pub fn tile_bounds(&self,id:TileId)->Option<[f64;4]>{
        if let Some(t)=self.tile(id){return Some(t.r#box);}let d=self.dynamic.as_ref()?;let s=&d.setup;let partial=id.0>=0&&id.1>=0&&i64::from(id.0)<i64::from(s.cols)&&i64::from(id.1)<i64::from(s.rows)&&((i64::from(id.0)==i64::from(s.cols)-1&&s.size[0]<f64::from(s.cols)*s.tile-0.5)||(i64::from(id.1)==i64::from(s.rows)-1&&s.size[1]<f64::from(s.rows)*s.tile-0.5));(partial||self.contains_tile(id)).then(||self.full_bounds(id))
    }
    pub fn grid_limits(&self)->Option<[[i32;2];2]>{let d=self.dynamic.as_ref()?;let s=&d.setup;Some([std::array::from_fn(|a|((d.domain[a]+s.origin[a])/s.tile).ceil()as i32),std::array::from_fn(|a|((d.domain[a+2]+s.origin[a])/s.tile).floor()as i32-1)])}
    pub fn check_index(&self,raw:&[u8],index:&MapIndex)->Result<()>{
        ensure!(index.area==self.recipe.base.area&&raw.len()==self.recipe.base.index_bytes&&hex(asset_hash::sha256(raw))==self.recipe.base.index_sha256,"actual countryside base map identity differs");Ok(())
    }
    pub fn recipe(&self)->&Recipe{&self.recipe}
    pub fn digest(&self)->[u8;32]{self.digest}
    pub fn size(&self)->[f64;2]{self.size}
    pub fn bounds(&self)->[f64;4]{self.bounds}
    pub fn tile(&self,id:TileId)->Option<&Tile>{self.recipe.records.binary_search_by_key(&[id.0,id.1],|t|t.tile).ok().map(|i|&self.recipe.records[i])}
    pub fn file(&self,path:&str)->Option<&File>{self.recipe.records.iter().flat_map(|t|[&t.json,&t.heights]).find(|f|f.path==path)}
    pub fn retained_bytes(&self)->Result<usize>{
        let r=&self.recipe;checked_bytes([size_of::<Self>(),self.dynamic.as_ref().and_then(|d|d.daily.as_ref()).map_or(0,|p|p.retained_bytes()),r.profile.capacity(),r.base.area.capacity(),r.base.index_sha256.capacity(),r.sources.iter().map(|(k,v)|k.capacity()+v.capacity()+96).sum(),r.archive.ranges.capacity()*size_of::<Range>(),r.archive.ranges.iter().map(|r|r.sha256.capacity()).sum(),r.inputs.capacity()*size_of::<File>(),r.elevation.capacity()*size_of::<File>(),r.inputs.iter().chain(&r.elevation).map(File::heap_bytes).sum(),r.records.capacity()*size_of::<Tile>(),r.records.iter().map(|t|t.json.heap_bytes()+t.heights.heap_bytes()).sum()])
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    #[ignore="requires SOP_COUNTRY_DATA/CACHE genuine prepared Source corridor"]
    fn actual_extent_preserves_city_domain_and_refuses_stale_inputs()->Result<()>{
        use crate::{TileMetadata,streaming::Coverage};use std::{path::PathBuf,sync::Arc};
        let data=PathBuf::from(std::env::var_os("SOP_COUNTRY_DATA").context("actual city data")?);let cache=PathBuf::from(std::env::var_os("SOP_COUNTRY_CACHE").context("actual derived country data")?);
        let raw=std::fs::read(data.join("index.json"))?;let mut index=MapIndex::decode(&raw)?;let original=index.clone();let manifest=std::fs::read(cache.join("manifest.json"))?;
        let extent=Arc::new(Extent::prepare(&manifest,&raw,&index)?);let retained=extent.retained_bytes()?;
        index.countryside=Some(extent.clone());let coverage=Coverage::new(&index);assert!(coverage.matches_index(&index));assert_eq!(index.size,original.size);assert_eq!(index.tiles,original.tiles);assert_eq!(index.effective_grid(),[7,5]);
        assert_eq!(coverage.at([746.07,278.31]),Some(TileId(5,3)));assert_eq!(Coverage::new(&original).at([746.07,278.31]),None);
        for t in extent.recipe().records.iter().filter(|t|t.tile[0]<0||t.tile[1]<0){
            let id=TileId(t.tile[0],t.tile[1]);let centre=[(t.r#box[0]+t.r#box[2])*0.5,(t.r#box[1]+t.r#box[3])*0.5];
            assert_eq!(coverage.at(centre),Some(id));assert_eq!(Coverage::new(&original).at(centre),None);
            assert_eq!(index.tile_bounds(id),Some(t.r#box));assert!(index.tile_ids().any(|t|t==id));
        }
        // A global larger bounding rectangle must not invent an unprepared
        // north strip beside another partial city tile.
        assert_eq!(coverage.at([300.,600.]),None);
        for t in &extent.recipe().records{let bytes=std::fs::read(cache.join(&t.json.path))?;t.json.check(&bytes)?;let tile=TileMetadata::decode(&bytes,&index,t.tile[0],t.tile[1])?;assert_eq!(tile.r#box,t.r#box);}
        let mut stale=raw.clone();stale.push(b' ');assert!(Extent::prepare(&manifest,&stale,&original).is_err());
        let mut changed:serde_json::Value=serde_json::from_slice(&manifest)?;changed["sources"]["src/countryside.ts"]=serde_json::json!("00");assert!(Extent::prepare(&serde_json::to_vec(&changed)?,&raw,&original).is_err());
        let mut foreign=index.clone();foreign.countryside=Some(Arc::new(Extent::prepare(&manifest,&raw,&original)?));assert!(!coverage.matches_index(&foreign));
        eprintln!("actual country immutable extent retained={retained}, base grid=25 effective=35; Source fields unchanged");Ok(())
    }
}
