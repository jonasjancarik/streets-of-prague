//! The existing Native Source car-area owner for a material profile without
//! a Traffic picture cohort. No texture, car, movement or world owner is added.
use crate::native_car_environment::{CarAreas,DISTRICT_BYTES};
use anyhow::{Context,Result,ensure};
use sop_render::car_environment::frame::{AreaCache,AREA_CAPACITY,MAX_DISTRICT_BYTES};
use sop_world::{MapIndex,streaming::{Cache,TemporaryCpu},tile_job::PreparedTile};
use std::{mem::size_of,sync::{Arc,Weak}};
const COLD_BYTES:usize=crate::native_car_environment::SOURCE_COLD_BYTES;
// Raw Vec current/growth, the established16x bounded JSON recipe, final
// district table, full area cache and actual transport/owner headers.
const COLD_FIXED:usize=18*DISTRICT_BYTES+MAX_DISTRICT_BYTES
    +AreaCache::capacity_bytes(AREA_CAPACITY)+size_of::<Owner>()+size_of::<CarAreas>()
    +2*size_of::<crate::browser::FetchAssets>()+4*size_of::<String>()+1024;
const _:()=assert!(COLD_FIXED<COLD_BYTES);
pub(crate) struct Owner{areas:CarAreas,map:Weak<MapIndex>,credit:TemporaryCpu}
impl Owner{
    pub async fn prepare(cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,base:&str)->Result<Self>{
        let mut credit=cache.reserve_temporary_cpu(COLD_BYTES).context("Source foreground car areas cold credit")?;
        ensure!(base.len().checked_mul(4).and_then(|n|n.checked_add(COLD_FIXED)).is_some_and(|n|n<=credit.bytes()),"Source car areas URL/decoder cold invoice");
        let mut areas=CarAreas::new()?;areas.set_centre(index)?;
        let data=crate::browser::FetchAssets(base.to_owned());
        // read_limited validates every incoming chunk BEFORE allocating/copying
        // its bounded Rust buffer. Only an authenticated HTTP404 is absence.
        let result=data.read_limited("districts.json",None,DISTRICT_BYTES,true).await
            .and_then(|raw|raw.as_ref().map(|b|crate::native_car_environment::decode(b)).transpose());
        drop(data);
        areas.install_loaded(result)?;
        // Native result policy consumes the exact decoded data. Raw/decoded
        // transport temporaries are gone before shrinking this SAME loan.
        let bytes=size_of::<Self>()-size_of::<CarAreas>()+areas.retained_bytes();
        ensure!(bytes<=credit.bytes(),"Source foreground complete car areas retained invoice");credit.shrink_to(bytes)?;
        Ok(Self{areas,map:Arc::downgrade(index),credit})
    }
    pub fn areas(&mut self,index:&Arc<MapIndex>)->Result<&mut CarAreas>{
        ensure!(Weak::ptr_eq(&self.map,&Arc::downgrade(index)),"Source foreground car areas map owner changed");Ok(&mut self.areas)
    }
    pub fn reset_scene(&mut self){self.areas.reset_scene();}
    pub fn bytes(&self)->usize{self.credit.bytes()}
    pub fn status(&self)->serde_json::Value{serde_json::json!({"owner":"foreground","cpu_bytes":self.bytes(),"cold_bytes":COLD_BYTES,"areas":self.areas.status()})}
}
