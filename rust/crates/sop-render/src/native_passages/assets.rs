//! Actual Source passage and shop atlases, distinct declared colour spaces.
use anyhow::{Result,ensure};
use crate::canonical_hash::{digest,sha256};
use image::{ColorType,ImageDecoder,codecs::webp::WebPDecoder};
use std::io::Cursor;
pub const WIDTH:u32=1024;
pub const CPU_BYTES:usize=8*1024*1024;
pub const GPU_BYTES:u64=11_184_808+160;
pub const PREPARATION_BYTES:u64=32*1024*1024;
const PASSAGE_SHA:[u8;32]=digest(b"01f32795b214238595e3cba06a20d471acd13bab1075d5f4ce6078c4b146610e");
const SHOPS_SHA:[u8;32]=digest(b"65ab04074333fe6ebea0af9a4f2f42d9705142424fd1f1c5130a236b89589a7c");
pub struct Prepared {pub(super) passage:Vec<u8>,pub(super) shops:Vec<u8>}
fn decode(bytes:&[u8])->Result<Vec<u8>>{
    let d=WebPDecoder::new(Cursor::new(bytes))?;ensure!(!d.has_animation()&&d.dimensions()==(WIDTH,WIDTH)&&d.color_type()==ColorType::Rgb8,"actual passage RGB atlas profile");
    let mut rgb=vec![0;WIDTH as usize*WIDTH as usize*3];d.read_image(&mut rgb)?;
    let mut rgba=Vec::with_capacity(WIDTH as usize*WIDTH as usize*4);
    for row in rgb.as_chunks::<3072>().0.iter().rev(){for p in row.as_chunks::<3>().0{rgba.extend_from_slice(&[p[0],p[1],p[2],255]);}}
    Ok(rgba)
}
impl Prepared {
    pub fn decode(passage:&[u8],shops:&[u8])->Result<Self>{
        ensure!(passage.len()==256366&&sha256(passage)==PASSAGE_SHA&&shops.len()==331738&&sha256(shops)==SHOPS_SHA,"actual Source passage/stock atlas identity");
        let result=Self{passage:decode(passage)?,shops:decode(shops)?};ensure!(result.retained_bytes()==CPU_BYTES,"passage decoded atlas credit");Ok(result)
    }
    pub fn retained_bytes(&self)->usize{self.passage.capacity()+self.shops.capacity()}
}
