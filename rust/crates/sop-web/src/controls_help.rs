//! One cached, prepaid control card. HTML owns only modal focus/pause routing.
use anyhow::{Context,Result,ensure};
use sop_app::controls_help::{Card,Context as HelpContext};
use sop_world::{streaming::{Cache,TemporaryCpu},tile_job::PreparedTile};
use std::{io::Write,mem::size_of};

pub(crate) struct State {
    context:HelpContext,
    street:bool,
    beacon:bool,
    json:String,
    _credit:Option<TemporaryCpu>,
}
struct Count(usize);
impl Write for Count {
    fn write(&mut self,bytes:&[u8])->std::io::Result<usize>{self.0=self.0.checked_add(bytes.len()).ok_or_else(||std::io::Error::other("control card size"))?;Ok(bytes.len())}
    fn flush(&mut self)->std::io::Result<()>{Ok(())}
}
impl State {
    pub fn matches(&self,context:HelpContext,street:bool,beacon:bool)->bool{self.context==context&&self.street==street&&self.beacon==beacon}
    pub fn new(context:HelpContext,street:bool,beacon:bool,cache:Option<&Cache<PreparedTile>>)->Result<Self>{
        let card=sop_app::controls_help::browser_card(context,street,beacon);
        let mut count=Count(0);serde_json::to_writer(&mut count,&card)?;
        // Exact serialized UTF8 storage, an outbound clone, and at most two
        // UTF16 bytes per UTF8 byte on the host. Stack/card/header scratch is
        // bounded by the actual types. No per-frame card/string construction.
        let bytes=count.0.checked_mul(4).and_then(|n|n.checked_add(size_of::<Self>()+size_of::<Card>()+2*size_of::<String>())).context("control card invoice")?;
        let credit=match cache{Some(cache)=>Some(cache.reserve_temporary_cpu(bytes).context("control card shared CPU prepayment")?),None=>None};
        let mut json=Vec::with_capacity(count.0);serde_json::to_writer(&mut json,&card)?;
        ensure!(json.len()==count.0&&json.capacity()==count.0,"control card exact allocation");
        Ok(Self{context,street,beacon,json:String::from_utf8(json)?,_credit:credit})
    }
    pub fn json(&self)->String{self.json.clone()}
    pub fn bytes(&self)->usize{self._credit.as_ref().map_or(0,TemporaryCpu::bytes)}
}
