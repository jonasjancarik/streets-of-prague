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
/// Loans belong to the SAME candidate/live Gpu as its renderer. The field is
/// declared after Renderer so resources retire before their budget is refunded.
/// Upload credits last through the existing bounded avatar preparation poll.
pub struct CityPeopleCredit {
    cpu: sop_world::streaming::TemporaryCpu,
    gpu: sop_world::streaming::TemporaryGpu,
    recurring: sop_world::streaming::TemporaryGpu,
    upload_cpu: Option<sop_world::streaming::TemporaryCpu>,
    upload_gpu: Option<sop_world::streaming::TemporaryGpu>,
}
impl CityPeopleCredit {
    pub fn reserve<T>(cache: &sop_world::streaming::Cache<T>, cpu: usize, gpu: usize, pose: usize) -> anyhow::Result<Self> {
        use anyhow::Context;
        let cpu = cache.reserve_temporary_cpu(cpu + std::mem::size_of::<Self>()).context("Source M013 coordinator/pose CPU credit")?;
        let gpu = cache.reserve_temporary_gpu(gpu).context("Source M013 retained GPU credit")?;
        let recurring=cache.reserve_temporary_gpu(pose.next_multiple_of(4096)).context("Source civilian pose recurring Queue credit")?;
        let upload_cpu = cache.reserve_temporary_cpu(pose + std::mem::size_of::<sop_render::avatar::ReadyAvatar>()).context("Source M013 temporary pose CPU credit")?;
        let upload_gpu = cache.reserve_temporary_gpu(gpu.bytes() + std::mem::size_of::<sop_world::models::avatar::AvatarUniform>()).context("Source M013 upload/single-pose GPU credit")?;
        Ok(Self { cpu, gpu, recurring, upload_cpu: Some(upload_cpu), upload_gpu: Some(upload_gpu) })
    }
    pub fn prepared(&mut self, cpu: usize, gpu: usize) -> anyhow::Result<()> {
        anyhow::ensure!(cpu <= self.cpu.bytes() && gpu <= self.gpu.bytes(), "actual Source M013 retained invoice");
        let mut unused=self.gpu.split_owned(0)?;self.gpu.prepare_transfer(&mut unused,gpu)?.publish();
        // prepare_role_avatars has submitted and waited for these actual writes.
        self.upload_gpu = None;
        self.upload_cpu = None;
        Ok(())
    }
    pub fn acknowledged(&self)->bool{self.upload_cpu.is_none()&&self.upload_gpu.is_none()}
    pub fn actual_pose_queue(&mut self,bytes:usize)->anyhow::Result<()>{
        anyhow::ensure!(self.acknowledged()&&bytes<=self.recurring.bytes(),"actual acknowledged civilian pose Queue bound");
        let mut unused=self.recurring.split_owned(0)?;self.recurring.prepare_transfer(&mut unused,bytes)?.publish();Ok(())
    }
    pub fn into_retained(mut self)->(sop_world::streaming::TemporaryCpu,sop_world::streaming::TemporaryGpu){assert!(self.acknowledged(),"actual M013 upload must acknowledge before shared ownership transfer");let total=self.gpu.bytes().checked_add(self.recurring.bytes()).expect("same actual adopted pose/current sum");self.gpu.prepare_transfer(&mut self.recurring,total).expect("same actual Cache pose/current ledger").publish();(self.cpu,self.gpu)}
    pub fn bytes(&self) -> (usize, usize) { (self.cpu.bytes(), self.gpu.bytes()+self.recurring.bytes()) }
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
    fn same_cache_picture_candidate_refunds_failure_and_retains_live_owner() {
        // Source simple bank owns its actual retained + recurring Queue + cold
        // parts overlap; failed admission refunds only unused candidate loans.
        {
            let cache=sop_world::streaming::Cache::<()>::new(sop_world::streaming::Budget{tiles:1,jobs:1,cpu_bytes:64*1024,gpu_bytes:1295}).unwrap();
            let current=crate::native_simple_people_gpu::Credit::reserve(&cache,1,2,false).unwrap();
            assert_eq!(cache.counts().external_gpu_bytes,648);
            let cpu=cache.counts().cpu_bytes;assert!(crate::native_simple_people_gpu::Credit::reserve(&cache,1,2,false).is_err());
            assert_eq!(cache.counts().external_gpu_bytes,648);assert_eq!(cache.counts().cpu_bytes,cpu);drop(current);assert_eq!(cache.counts().external_gpu_bytes,0);
        }
        let cpu = 1024 + std::mem::size_of::<CityPeopleCredit>();
        let temporary = 128 + std::mem::size_of::<sop_render::avatar::ReadyAvatar>();
        let gpu = 1024;
        let upload = gpu + std::mem::size_of::<sop_world::models::avatar::AvatarUniform>();
        let cache = sop_world::streaming::Cache::<()>::new(sop_world::streaming::Budget {
            tiles: 1, jobs: 1, cpu_bytes: 3 * (cpu + temporary), gpu_bytes: 2 * (gpu+4096) + upload - 1,
        }).unwrap();
        let mut current = CityPeopleCredit::reserve(&cache, 1024, gpu, 128).unwrap();
        current.prepared(1024, gpu).unwrap();
        assert_eq!(cache.counts().external_gpu_bytes, gpu+4096);
        let before = cache.counts().cpu_bytes;
        // Fails at upload admission, after retained CPU/GPU reservations.
        assert!(CityPeopleCredit::reserve(&cache, 1024, gpu, 128).is_err());
        assert_eq!(cache.counts().external_gpu_bytes, gpu+4096);
        assert_eq!(cache.counts().cpu_bytes, before);
        let mut live = Some(current);
        let mut generation = 9;
        let (_, retired) = take(&mut live, &mut generation).unwrap().unwrap();
        assert_eq!(cache.counts().external_gpu_bytes, gpu+4096);
        assert!(live.is_none());
        drop(retired);
        assert_eq!(cache.counts().external_gpu_bytes, 0);
        assert_eq!(cache.counts().cpu_bytes, 0);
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

/// Exact old/new Cache ownership for the historical bank before pool adoption.
/// No renderer/resource changes occur in this synchronous handoff.
pub struct CityPeopleTransfer{
    cpu:Option<sop_world::streaming::TemporaryCpu>,gpu:Option<sop_world::streaming::TemporaryGpu>,recurring:Option<sop_world::streaming::TemporaryGpu>,
    upload_cpu:Option<sop_world::streaming::TemporaryCpu>,upload_gpu:Option<sop_world::streaming::TemporaryGpu>,
}
impl CityPeopleTransfer{
    pub fn prepare<T>(cache:&sop_world::streaming::Cache<T>,old:&CityPeopleCredit)->anyhow::Result<Self>{
        use anyhow::Context;
        let cpu=|old:&sop_world::streaming::TemporaryCpu|if cache.owns_temporary_cpu(old){Ok(None)}else{cache.reserve_temporary_cpu(old.bytes()).map(Some).context("incoming Cache actual civilian CPU")};
        let gpu=|old:&sop_world::streaming::TemporaryGpu|if cache.owns_temporary_gpu(old){Ok(None)}else{cache.reserve_temporary_gpu(old.bytes()).map(Some).context("incoming Cache actual civilian current/Queue")};
        Ok(Self{cpu:cpu(&old.cpu)?,gpu:gpu(&old.gpu)?,recurring:gpu(&old.recurring)?,upload_cpu:old.upload_cpu.as_ref().map(cpu).transpose()?.flatten(),upload_gpu:old.upload_gpu.as_ref().map(gpu).transpose()?.flatten()})
    }
    pub fn publish(self,old:&mut CityPeopleCredit){if let Some(value)=self.cpu{old.cpu=value;}
        if let Some(value)=self.gpu{old.gpu=value;}
        if let Some(value)=self.recurring{old.recurring=value;}
        if let Some(value)=self.upload_cpu{old.upload_cpu=Some(value);}
        if let Some(value)=self.upload_gpu{old.upload_gpu=Some(value);}}
}
