//! One immutable Source density raster, independent of sound/device gestures.
//! The exclusive SourceJob pays reads, PNG decode and escaping storage first.
use super::*;
use sop_world::ambience_spatial::{self as spatial,FootfallMap,FootfallMeta};
use std::{io::Cursor,mem::size_of};
pub(super) const DECODER:usize=8*1024*1024;
// Whole encoded inputs + gray pixels + Float32 shares + the decoder, including
// actual headers/625 sample offsets. No population or renderer cap is changed.
pub(super) const COLD_BYTES:usize=spatial::MAX_PNG_BYTES+spatial::MAX_META_BYTES
    +spatial::MAX_CELLS*5+DECODER+64*1024;
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub(super) struct Key{pub epoch:u64}
pub(super) struct Payload{map:FootfallMap,meta_hash:[u8;32],png_hash:[u8;32]}
pub(crate) struct Prepared{
    pub density:Arc<crate::world_audio::Density>,
    map:Weak<MapIndex>,key:Key,meta_hash:[u8;32],png_hash:[u8;32],
}
/// Arrest/arrival borrows the SAME admitted pixels and exact WalkGraph scope.
/// Cloning this view only increments existing Arc/Weak counters; no raster,
/// topology, request or independent budget is constructed.
pub(crate) struct ArrivalDensity{
    density:Arc<crate::world_audio::Density>,
    map:Weak<MapIndex>,
    graph:sop_core::network::WalkGraphIdentity,
}
impl crate::native_onfoot_arrival::Density for ArrivalDensity{
    fn owns(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph)->bool{
        self.map.ptr_eq(&Arc::downgrade(index))&&graph.owns_identity(&self.graph)
    }
    fn pull(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph,edge:&sop_core::network::WalkEdge)->Result<f64,sop_core::network::NetworkError>{
        if !self.owns(index,graph)||!graph.owns_edge(edge)||edge.refs()==0{return Err(sop_core::network::NetworkError::Invalid("arrival density actual map/graph/edge"));}
        crate::traffic::people::pull(&self.density.map,edge)
    }
}
impl Payload{
    pub async fn prepare(data:&Data,index:&MapIndex,available:usize,cancel:&dyn Fn()->bool)->Result<Self>{
        ensure!(available>=COLD_BYTES&&!cancel(),"Source Footfall paid cold recipe/cancellation");
        let meta=data.base.read_limited("footfall.json",data.signal.as_ref(),spatial::MAX_META_BYTES,false).await?.context("actual map Footfall metadata")?;
        ensure!(!cancel(),"Source Footfall cancelled after metadata");
        let png=data.base.read_limited("footfall.png",data.signal.as_ref(),spatial::MAX_PNG_BYTES,false).await?.context("actual map Footfall raster")?;
        ensure!(!cancel(),"Source Footfall cancelled after raster");
        Self::decode(index,&meta,&png,available,cancel)
    }
    fn decode(index:&MapIndex,raw:&[u8],png:&[u8],available:usize,cancel:&dyn Fn()->bool)->Result<Self>{
        let meta=FootfallMeta::decode(raw)?;
        let expected=[-index.origin[0],-index.origin[1],index.size[0]-index.origin[0],index.size[1]-index.origin[1]];
        ensure!(meta.r#box().into_iter().zip(expected).all(|(a,b)|(a-b).abs()<=0.005_001),"Source Footfall actual map box");
        let size=spatial::qualified_gray8_png(png)?;
        ensure!(size==meta.size(),"Source Footfall qualified intrinsic dimensions");
        let pixels=size[0].checked_mul(size[1]).context("Source Footfall pixels")?;
        let retained=FootfallMap::retained_bytes_bound(&meta)?+size_of::<Prepared>()+size_of::<crate::world_audio::Density>()+4*size_of::<usize>();
        let phase=sop_world::streaming::checked_bytes([raw.len(),png.len(),DECODER,pixels,retained])?;
        ensure!(phase<=available&&!cancel(),"Source Footfall preallocation phase");
        let decoder=png::Decoder::new_with_limits(Cursor::new(png),png::Limits{bytes:DECODER});
        let mut reader=decoder.read_info()?;
        ensure!(reader.output_buffer_size()==Some(pixels),"Source Footfall gray8 output");
        let mut red=Vec::new();red.try_reserve_exact(pixels)?;red.resize(pixels,0);
        let out=reader.next_frame(&mut red)?;
        ensure!(out.buffer_size()==pixels&&out.color_type==png::ColorType::Grayscale&&out.bit_depth==png::BitDepth::Eight&&!cancel(),"Source Footfall decoded gray8 receipt");
        let map=FootfallMap::from_red(meta,size,&red)?;
        ensure!(!cancel(),"Source Footfall cancelled before escape");
        Ok(Self{map,meta_hash:sop_world::asset_hash::sha256(raw),png_hash:sop_world::asset_hash::sha256(png)})
    }
    pub fn publish(self,key:Key,index:&Arc<MapIndex>,mut loan:TemporaryCpu,cache:&Cache<PreparedTile>)->Result<Prepared>{
        ensure!(cache.owns_temporary_cpu(&loan),"Source Footfall same Cache owner");
        let bytes=self.map.retained_bytes()+size_of::<Prepared>()+size_of::<crate::world_audio::Density>()+4*size_of::<usize>();
        ensure!(bytes<=loan.bytes(),"Source Footfall escaping invoice");loan.shrink_to(bytes)?;
        Ok(Prepared{density:Arc::new(crate::world_audio::Density{map:self.map,charge:loan}),map:Arc::downgrade(index),key,meta_hash:self.meta_hash,png_hash:self.png_hash})
    }
}
impl Prepared{
    pub fn arrival(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph)->Result<ArrivalDensity>{
        ensure!(self.owns(index),"arrival density same published map");
        Ok(ArrivalDensity{density:self.density.clone(),map:self.map.clone(),graph:graph.identity()})
    }
    pub fn owns(&self,index:&Arc<MapIndex>)->bool{self.map.ptr_eq(&Arc::downgrade(index))}
    pub fn hashes(&self)->([u8;32],[u8;32]){(self.meta_hash,self.png_hash)}
    pub fn map(&self,index:&Arc<MapIndex>)->Result<&FootfallMap>{ensure!(self.owns(index),"Source Footfall same map");Ok(&self.density.map)}
    pub fn bytes(&self)->usize{self.density.charge.bytes()}
    pub fn status(&self)->serde_json::Value{serde_json::json!({"key":self.key,"cpu_bytes":self.bytes(),"meta_sha256":self.meta_hash,"png_sha256":self.png_hash,"size":self.density.map.meta().map(FootfallMeta::size),"source":"single_SourceJob_qualified_gray8"})}
}
