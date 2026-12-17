//! Linear browser save candidate; the old public scene remains the sole scene.
//! CPU-only constructors/support jobs finish before new Scene allocation, so
//! its 146 MiB rigid owner never overlaps another 368 MiB ground-worker demand.
use super::*;
use std::mem::size_of;
pub(crate) struct Request{pub raw:String,pub loan:TemporaryCpu}
pub(crate) struct Candidate{
    pub session:crate::session::Session,pub game:Game,pub seed:Game,
    pub city:Box<crate::traffic::City>,pub grounds:grounds::State,
    pub owner:Option<Box<crate::van::Owner>>,pub physics:Option<crate::rapier::State>,
    pub detailed:Option<crate::detailed::State>,pub previous_epoch:u64,pub ready:bool,
    pub request:Request,
}
impl Request{
    pub fn reserve(cache:&Cache<PreparedTile>,raw:&str,mvp:&sop_app::mvp::Mvp)->Result<Self>{
        ensure!(raw.len()<=sop_app::persistence::DecodeLimits::default().max_bytes,"Source arrival document bound");
        // Flat lossless Object owns raw subtrees and decoded top-level keys,
        // UTF16 index keys/Vec entries/BTree nodes; each needs >=4 input bytes.
        //64B/input byte conservatively covers those simultaneous capacities
        // and decode/normalization overlap, including the retained exact raw.
        let bytes=raw.len().checked_mul(64).and_then(|n|n.checked_add(size_of::<Candidate>()+size_of::<Request>()+128*1024+crate::detailed::candidate_bytes(mvp))).context("Source arrival input/candidate invoice")?;
        let loan=cache.reserve_temporary_cpu(bytes).context("Source arrival old+candidate CPU admission")?;
        let mut copy=String::new();copy.try_reserve_exact(raw.len())?;copy.push_str(raw);
        Ok(Self{raw:copy,loan})
    }
}
impl Candidate{
    pub fn epoch(&self)->u64{self.city.epoch}
    pub fn cpu_bytes(&self)->usize{self.request.loan.bytes()+self.city.bytes()+self.city.graph_bytes()+self.city.buses.as_ref().map_or(0,|b|b.private_cpu_bytes())+self.city.wanted.wrapper_cpu_bytes()+self.grounds.bytes()+self.owner.as_ref().or_else(||self.physics.as_ref().and_then(|p|p.owner.as_ref())).map_or(0,|o|o.cpu_bytes())+self.physics.as_ref().map_or(0,|p|p.cpu_reservation())}
    pub fn status(&self)->serde_json::Value{serde_json::json!({"epoch":self.epoch(),"previous_epoch":self.previous_epoch,"ready":self.ready,"cpu_bytes":self.cpu_bytes(),"city":self.city.status(),"grounds":self.grounds.status(),"scene_prepared":self.physics.is_some()})}
}
