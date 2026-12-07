//! Actual installed post/river owners, separate from target pixels and shadow
//! maps. No fixed-carve category or other actor's reservation is borrowed.
use anyhow::{Context,Result,ensure};
use sop_world::streaming::{Cache,TemporaryGpu,GpuTransfer};
pub(crate) struct AuxiliaryCredit {pub(crate) gpu:TemporaryGpu}
impl AuxiliaryCredit {
    pub(crate) fn reserve<T>(cache:&Cache<T>,retained:usize,queue:usize)->Result<Self>{
        Ok(Self{gpu:cache.reserve_temporary_gpu(retained.checked_add(queue).context("Source post/river Queue invoice overflow")?)
            .context("same-cache Source post/river retained/Queue credit")?})
    }
    pub(crate) fn owns<T>(&self,cache:&Cache<T>)->bool{cache.owns_temporary_gpu(&self.gpu)}
    pub(crate) fn bytes(&self)->usize{self.gpu.bytes()}
    /// Only after real preparation acknowledgement; unused cold/Queue quota
    /// refunds after the actual renderer's installed owners have been measured.
    pub(crate) fn prepared_bytes(&mut self,actual:usize)->Result<()> {
        ensure!(actual<=self.gpu.bytes(),"actual post/river retained owner exceeds prepaid cold invoice");
        let spare=self.gpu.bytes()-actual;drop(self.gpu.split_owned(spare)?);Ok(())
    }
    pub(crate) fn transfer<'a>(&'a mut self,candidate:&'a mut TemporaryGpu,retained:usize)->Result<GpuTransfer<'a>>{
        self.gpu.prepare_transfer(candidate,retained)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn cache(gpu:usize)->Cache<()>{Cache::new(sop_world::streaming::Budget{tiles:1,jobs:1,cpu_bytes:4096,gpu_bytes:gpu}).unwrap()}
    #[test]
    fn actual_post_river_auxiliary_current_overlap_cancel_and_handoff_keep_each_ledger_paid(){
        let c=cache(960);let mut current=AuxiliaryCredit::reserve(&c,384,0).unwrap();
        let mut candidate=AuxiliaryCredit::reserve(&c,512,64).unwrap();
        assert_eq!(c.counts().external_gpu_bytes,960);assert!(current.owns(&c));
        assert!(AuxiliaryCredit::reserve(&c,1,0).is_err());
        drop(candidate);assert_eq!(c.counts().external_gpu_bytes,384,"cancel refunds only unused candidate");
        candidate=AuxiliaryCredit::reserve(&c,512,64).unwrap();
        assert!(candidate.prepared_bytes(577).is_err());assert_eq!(c.counts().external_gpu_bytes,960);
        candidate.prepared_bytes(512).unwrap();assert_eq!(c.counts().external_gpu_bytes,896,"acknowledged Queue payload retired");
        let transfer=current.transfer(&mut candidate.gpu,512).unwrap();
        assert_eq!(c.counts().external_gpu_bytes,896,"old resources still paid before actual owner publication");
        transfer.publish();drop(candidate);assert_eq!(current.bytes(),512);assert_eq!(c.counts().external_gpu_bytes,512);
        let incoming=cache(512);let next=AuxiliaryCredit::reserve(&incoming,current.bytes(),0).unwrap();
        assert_eq!(c.counts().external_gpu_bytes,512);assert_eq!(incoming.counts().external_gpu_bytes,512);
        assert!(!current.owns(&incoming));assert!(next.owns(&incoming));drop(current);assert_eq!(c.counts().external_gpu_bytes,0);
        drop(next);assert_eq!(incoming.counts().external_gpu_bytes,0);
        let c=cache(959);let current=AuxiliaryCredit::reserve(&c,384,0).unwrap();
        assert!(AuxiliaryCredit::reserve(&c,512,64).is_err());assert_eq!(c.counts().external_gpu_bytes,384);drop(current);
        assert_eq!(c.counts().external_gpu_bytes,0);
    }
}
