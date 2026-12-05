//! Selected authentic complete street-car resources. Same shared renderer and
//! linear road owner; no actor, movement, material or formation implementation.
use super::Request;
use anyhow::{Context,Result,ensure};
use sop_render::{Renderer,formed_sedan};
use sop_world::{AssetSource,models::{formed_sedan::PreparedFormedSedan,formed_coupe::PreparedFormedCoupe},streaming::{Cache,TemporaryCpu},tile_job::PreparedTile};
use std::{mem::size_of,sync::Arc};
pub(super) const COLD:usize=64*1024*1024;
// Includes the complete existing near formed-Instance vector and both retained
// Sedan pose/ID staging vectors, plus installed-family metadata. Not new slots.
pub(super) const PICTURE_CPU:usize=formed_sedan::MAX_INSTANCES*(formed_sedan::POSE_BYTES+8+size_of::<formed_sedan::Instance>())+64*1024;
pub(super) const EMBEDDED:usize=sop_world::models::formed_sedan::PORTABLE_BYTES.len()+sop_world::models::formed_coupe::PORTABLE_BYTES.len()+sop_world::models::formed_sedan::textures::InstrumentTexture::embedded_bytes();
enum Source{Sedan(Arc<PreparedFormedSedan>),Coupe(Arc<PreparedFormedCoupe>)}
pub(super) struct Family{source:Source,_retained:TemporaryCpu}
fn json_bytes(bytes:&[u8])->Result<usize>{
    ensure!(bytes.len()>=20&&&bytes[..4]==b"glTF","formed source GLB header");
    let n=u32::from_le_bytes(bytes[12..16].try_into()?)as usize;
    ensure!(n<=1024*1024&&20+n<=bytes.len(),"formed source JSON child");Ok(n)
}
impl Family{
    pub async fn prepare(cache:&Cache<PreparedTile>,assets:&impl AssetSource,request:Request)->Result<Option<Self>>{
        if !matches!(request,Request::Sedan|Request::Coupe){return Ok(None);}
        let cold=cache.reserve_temporary_cpu(COLD).context("complete formed source cold credit")?;
        let cars=assets.read("cars.glb").await?;
        let body=assets.read(if request==Request::Sedan{"sedan-street.glb"}else{"coupe-street.glb"}).await?;
        let weave=if request==Request::Sedan{Some(assets.read("sedan-upholstery.webp").await?)}else{None};
        // The authenticated original GLB's JSON, decoder fallback, bridge copy,
        // complete prepared body and texture decode coexist under this one loan.
        let expanded=if request==Request::Sedan{5_850_967}else{2_326_883};
        let recipe=cars.capacity()+body.capacity()+weave.as_ref().map_or(0,Vec::capacity)+expanded
            +16*1024*1024+16*1024*1024+(json_bytes(&cars)?+json_bytes(&body)?)*16
            +1024*1024+sop_render::formed_sedan::textures::CANONICAL_DECODE_REGRESSION_BYTES+2*1024*1024;
        ensure!(recipe<=cold.bytes(),"formed actual whole cold recipe exceeds prepaid child: {recipe}");
        let source=if request==Request::Sedan{Source::Sedan(Arc::new(PreparedFormedSedan::from_portable(&cars,&body,weave.as_deref().context("actual upholstery")?)?))}
            else{Source::Coupe(Arc::new(PreparedFormedCoupe::from_portable(&cars,&body)?))};
        let bytes=match &source{Source::Sedan(s)=>s.retained_bytes(),Source::Coupe(s)=>s.retained_bytes()};
        let retained=cache.reserve_temporary_cpu(bytes+PICTURE_CPU+size_of::<Self>()+2*size_of::<usize>()).context("formed source/renderer retained owner credit")?;
        drop(weave);drop(body);drop(cars);drop(cold);
        Ok(Some(Self{source,_retained:retained}))
    }
    pub fn gpu_bytes(&self)->usize{match self.source{Source::Sedan(_)=>formed_sedan::OWNED_GPU_BYTES as usize,Source::Coupe(_)=>sop_render::formed_coupe::OWNED_GPU_BYTES as usize}}
    pub async fn prepare_gpu(&self,cache:&Cache<PreparedTile>,r:&mut Renderer)->Result<()>{
        // Encoded source and CPU model are separately retained/charged. This
        // cold loan covers actual texture decode and submitted Queue staging
        // through completion; the actor GPU old/new loan covers target+upload.
        let _cold=cache.reserve_temporary_cpu(COLD).context("formed GPU material/decode/Queue cold credit")?;
        match &self.source{
            Source::Sedan(s)=>{let ready=r.prepare_formed_sedan_portable(s).await?;ensure!(ready.profile()==formed_sedan::Profile::PortableSunHemi,"explicit formed portable profile");r.install_formed_sedan(s.clone(),ready)?;},
            Source::Coupe(s)=>{let ready=r.prepare_formed_coupe_portable(s).await?;ensure!(ready.profile()==formed_sedan::Profile::PortableSunHemi,"explicit Coupe portable profile");r.install_formed_coupe(s.clone(),ready)?;}
        }
        r.wait_source_preparation().await?;
        ensure!(r.retained_formed_sedan_bytes()+r.retained_formed_coupe_bytes()==self.gpu_bytes()as u64,"formed actual GPU recipe");
        ensure!(r.retained_near_city_car_cpu_bytes()+r.retained_formed_sedan_cpu_bytes()+r.retained_formed_coupe_cpu_bytes()<=sop_render::near_city_cars::BODY_PICTURE_CPU_BYTES+PICTURE_CPU,"formed actual complete picture CPU recipe");
        ensure!(self.ready(r),"formed complete current source not ready");Ok(())
    }
    /// The selected formed Sedan, whose cabin the native in-cab eye reads.
    pub fn sedan(&self)->Option<&PreparedFormedSedan>{match &self.source{Source::Sedan(s)=>Some(s.as_ref()),Source::Coupe(_)=>None}}
    pub fn ready(&self,r:&Renderer)->bool{match &self.source{Source::Sedan(s)=>r.formed_sedan_owns(s),Source::Coupe(s)=>r.formed_coupe_owns(s)}}
    pub fn status(&self)->serde_json::Value{serde_json::json!({"class":match self.source{Source::Sedan(_)=>"sedan",Source::Coupe(_)=>"coupe"},"retained_cpu":self._retained.bytes(),"gpu":self.gpu_bytes(),"cold_child":COLD,"near_substitute":false,"portable_requested":true})}
}
