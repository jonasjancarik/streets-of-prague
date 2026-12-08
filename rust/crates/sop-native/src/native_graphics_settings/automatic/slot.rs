//! The existing single worker/result owner, also retained after host cancellation.
use sop_world::streaming::TemporaryCpu;
use std::sync::{Mutex,atomic::AtomicBool};
pub(super) struct Slot<T> {
    // Drop actual result GPU owners before refunding the snapshot CPU receipt.
    pub value:Mutex<Option<T>>,
    pub cancel:AtomicBool,
    pub(super) _cpu:TemporaryCpu,
}
impl<T> Slot<T> {
    pub fn new(cpu:TemporaryCpu)->Self{Self{value:Mutex::new(None),cancel:AtomicBool::new(false),_cpu:cpu}}
    /// A busy current-Queue fence retains the SAME completed result and loans.
    /// Readiness errors propagate; neither a timeout nor a status read consumes it.
    pub fn take_if(&self,ready:impl FnOnce(&T)->anyhow::Result<bool>)->anyhow::Result<Option<T>>{
        let mut value=self.value.lock().unwrap();
        if let Some(result)=value.as_ref()&&ready(result)?{Ok(value.take())}else{Ok(None)}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget,Cache,TemporaryGpu};
    use std::sync::{Arc,atomic::Ordering};
    #[test]
    fn cancelled_quality_slot_retains_actual_worker_result_and_loans_until_last_drop(){
        let cache=Cache::<()>::new(Budget{tiles:1,jobs:1,cpu_bytes:128,gpu_bytes:64}).unwrap();
        let cpu=cache.reserve_temporary_cpu(48).unwrap();
        let gpu=cache.reserve_temporary_gpu(24).unwrap();
        let host=Arc::new(Slot::<TemporaryGpu>::new(cpu));let worker=host.clone();
        host.cancel.store(true,Ordering::Release);drop(host);
        assert!(worker.cancel.load(Ordering::Acquire));
        assert_eq!(cache.counts().cpu_bytes,48);assert_eq!(cache.gpu_limit(),40);
        // A late actual worker completion is retained in the same slot. A
        // cancellation signal never fabricates an ACK or refunds these owners.
        *worker.value.lock().unwrap()=Some(gpu);
        assert_eq!(cache.counts().cpu_bytes,48);assert_eq!(cache.gpu_limit(),40);
        drop(worker);assert_eq!(cache.counts().cpu_bytes,0);assert_eq!(cache.gpu_limit(),64);
    }
    #[test]
    fn probe_fence_keeps_prepared_and_acknowledged_quality_loans_until_real_readiness(){
        let cache=Cache::<()>::new(Budget{tiles:1,jobs:1,cpu_bytes:128,gpu_bytes:64}).unwrap();
        let slot=Arc::new(Slot::new(cache.reserve_temporary_cpu(48).unwrap()));
        let prepared=cache.reserve_temporary_gpu(24).unwrap();
        *slot.value.lock().unwrap()=Some(("prepared",prepared));
        assert!(slot.take_if(|_|Ok(false)).unwrap().is_none());
        assert_eq!(cache.gpu_limit(),40);assert_eq!(cache.counts().cpu_bytes,48);
        let (phase,loan)=slot.take_if(|_|Ok(true)).unwrap().unwrap();assert_eq!(phase,"prepared");
        *slot.value.lock().unwrap()=Some(("acknowledged",loan));
        assert!(slot.take_if(|_|Ok(false)).unwrap().is_none());
        assert!(slot.take_if(|_|Err(anyhow::anyhow!("actual device failure"))).is_err());
        assert_eq!(cache.gpu_limit(),40);assert!(slot.value.lock().unwrap().is_some());
        let (phase,loan)=slot.take_if(|_|Ok(true)).unwrap().unwrap();assert_eq!(phase,"acknowledged");
        assert_eq!(cache.gpu_limit(),40);drop(loan);assert_eq!(cache.gpu_limit(),64);
        drop(slot);assert_eq!(cache.counts().cpu_bytes,0);
        // Cancellation bypasses waiting only for an already acknowledged
        // completed worker result, whose real owners drop with the last slot.
        let slot=Arc::new(Slot::new(cache.reserve_temporary_cpu(48).unwrap()));
        *slot.value.lock().unwrap()=Some(cache.reserve_temporary_gpu(24).unwrap());
        slot.cancel.store(true,Ordering::Release);
        let loan=slot.take_if(|_|Ok(slot.cancel.load(Ordering::Acquire))).unwrap().unwrap();
        assert_eq!(cache.gpu_limit(),40);drop(slot);assert_eq!(cache.gpu_limit(),40);
        drop(loan);assert_eq!(cache.gpu_limit(),64);
    }

}
