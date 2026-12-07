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
}
