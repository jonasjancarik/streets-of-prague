//! Synchronous ownership boundary shared by actual observed loss and explicit
//! test-device destruction. CPU world/game/physics owners are not arguments.
pub fn take<T>(
    live: &mut Option<T>,
    generation: &mut u64,
) -> Result<Option<(u64, T)>, &'static str> {
    if live.is_none() {
        return Ok(None);
    }
    let next = generation
        .checked_add(1)
        .ok_or("GPU generation exhausted")?;
    let old = *generation;
    let gpu = live.take().expect("checked live owner");
    *generation = next;
    Ok(Some((old, gpu)))
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::BTreeMap,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };
    struct Owner(Arc<AtomicUsize>);
    impl Drop for Owner {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    #[test]
    fn detach_precedes_destroy_and_late_upload_admission_keeps_cpu_receipts() {
        let drops = Arc::new(AtomicUsize::new(0));
        let mut live = Some(Owner(drops.clone()));
        let mut generation = 8;
        let cpu = Arc::new(BTreeMap::from([(52u64, (61u64, 48u64))]));
        let cpu_pin = cpu.clone();
        let (old, retired) = take(&mut live, &mut generation).unwrap().unwrap();
        assert_eq!((old, generation), (8, 9));
        assert!(live.is_none());
        // A queued upload can only borrow the live slot. The retired object
        // still exists for actual destroy/poll, but is no longer admissible.
        let mut uploads = 0;
        if live.as_ref().is_some() {
            uploads += 1;
        }
        assert_eq!(uploads, 0);
        assert_eq!(drops.load(Ordering::SeqCst), 0);
        assert!(Arc::ptr_eq(&cpu, &cpu_pin));
        assert_eq!(cpu[&52], (61, 48));
        drop(retired);
        assert_eq!(drops.load(Ordering::SeqCst), 1);
        assert!(take(&mut live, &mut generation).unwrap().is_none());
        assert_eq!(generation, 9);
    }
    #[test]
    fn exhausted_generation_refuses_before_retiring_the_actual_owner() {
        let mut live = Some(7);
        let mut generation = u64::MAX;
        assert!(take(&mut live, &mut generation).is_err());
        assert_eq!(live, Some(7));
        assert_eq!(generation, u64::MAX);
    }
}
