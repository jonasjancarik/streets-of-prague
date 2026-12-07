//! Each mutable Scene-city owns its own fixed Graph allowance. Atomic arrival
//! prepays a second allowance from the SAME Cache while the old City stays live.
use anyhow::{Context,Result};
use sop_core::network::{GraphBudget,GraphLimits};
use sop_world::streaming::{Cache,TemporaryCpu};
use std::{mem::size_of,sync::Arc};
pub(super) const BYTES:usize=32*1024*1024;
pub(super) fn reserve<T>(cache:&Cache<T>)->Result<(GraphBudget,Arc<TemporaryCpu>)>{
    let bytes=BYTES+size_of::<TemporaryCpu>()+2*size_of::<usize>();
    let credit=cache.reserve_temporary_cpu(bytes).context("traffic city Graph prepayment")?;
    Ok((GraphBudget::new(GraphLimits{bytes:BYTES,..Default::default()}),Arc::new(credit)))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn actual_two_city_graphs_are_separately_paid_and_cancel_preserves_current(){
        use sop_world::streaming::Budget;
        let charge=BYTES+size_of::<TemporaryCpu>()+2*size_of::<usize>();
        let cache=Cache::<()>::new(Budget{cpu_bytes:2*charge,..Default::default()}).unwrap();
        let(old,old_credit)=reserve(&cache).unwrap();
        let old_memory=old.reserve_memory(29_839_517).unwrap();
        let before=old.usage();
        // The actual R183 old graph cannot fund another constructor bank.
        assert!(old.reserve_memory(4*1024*1024).is_err());
        let(next,next_credit)=reserve(&cache).unwrap();
        assert!(!old.same_owner(&next));
        assert_eq!(next.limits().bytes,BYTES);
        let next_memory=next.reserve_memory(BYTES).unwrap();
        assert!(next.reserve_memory(1).is_err());
        assert_eq!(cache.counts().cpu_bytes,2*charge);
        assert!(reserve(&cache).is_err());
        assert_eq!(old.usage().bytes,before.bytes);
        drop((next_memory,next,next_credit));
        assert_eq!(cache.counts().cpu_bytes,charge);
        assert_eq!(old.usage().bytes,before.bytes);
        let escaped=old_credit.clone();drop((old_memory,old,old_credit));
        assert_eq!(cache.counts().cpu_bytes,charge);
        drop(escaped);assert_eq!(cache.counts().cpu_bytes,0);
        let tight=Cache::<()>::new(Budget{cpu_bytes:2*charge-1,..Default::default()}).unwrap();
        let old=reserve(&tight).unwrap();assert!(reserve(&tight).is_err());
        assert_eq!(tight.counts().cpu_bytes,charge);drop(old);assert_eq!(tight.counts().cpu_bytes,0);
    }
}
