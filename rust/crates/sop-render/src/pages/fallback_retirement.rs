//! Pure ownership half of the Native page's real Queue/loss retirement.
pub(crate) fn retire(owner:Box<dyn Send+Sync>,lost:bool,flush:impl FnOnce(),ack:impl FnOnce(Box<dyn Send+Sync>)){
    if lost{drop(owner);}else{flush();ack(owner);}
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::sync::{Arc,atomic::{AtomicUsize,Ordering}};
    struct Owner(Arc<AtomicUsize>);
    impl Drop for Owner{fn drop(&mut self){assert_eq!(self.0.fetch_add(1,Ordering::AcqRel),0);}}
    #[test]
    fn page_retirement_preserves_owner_until_actual_ack_and_lost_device_needs_no_submit(){
        let alive=Arc::new(AtomicUsize::new(0));let order=std::cell::Cell::new(0);let mut pending=None;
        retire(Box::new(Owner(alive.clone())),false,||{assert_eq!(order.replace(1),0);},|owner|{assert_eq!(order.replace(2),1);pending=Some(owner);});
        assert_eq!(alive.load(Ordering::Acquire),0,"Page/Streaming scope ending cannot refund before acknowledgement");
        drop(pending.take());assert_eq!(alive.load(Ordering::Acquire),1);
        let lost=Arc::new(AtomicUsize::new(0));
        retire(Box::new(Owner(lost.clone())),true,||panic!("lost device cannot submit"),|_|panic!("lost device cannot await successful Queue callback"));
        assert_eq!(lost.load(Ordering::Acquire),1,"actual lost resources release without callback leak");
    }
}
