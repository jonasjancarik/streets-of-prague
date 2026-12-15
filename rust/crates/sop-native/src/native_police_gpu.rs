//! Actual Native full-Police resources use the SAME Cache as streamed pages.
//! Gpu declares these loans after Renderer: dead resources retire first.
use anyhow::{Context,Result,ensure};
use sop_render::Renderer;
use std::sync::{Arc, Mutex};
use sop_world::streaming::{Cache,TemporaryCpu,TemporaryGpu};
use crate::native_police_assets::Assets;
const PRIMARY:usize=sop_render::police_cars::MAX_INSTANCES;
pub struct Credit{
    pending:PendingPackets,
    cpu:TemporaryCpu,
    resident:TemporaryGpu,
    recurring:TemporaryGpu,
    failed_upload:Option<TemporaryGpu>,
}
impl Credit{
 pub fn reserve(funding:&mut crate::streaming::ActorFunding<'_>,r:&Renderer,assets:&Assets)->Result<Option<Self>>{
    let cache=funding.cache;
    let mut cpu=sop_render::police_cars::cpu_preparation_bytes(&assets.bodies)+std::mem::size_of::<Self>()+std::mem::size_of::<Mutex<Packets<wgpu::SubmissionIndex>>>()+3*std::mem::size_of::<Packet>()+2*std::mem::size_of::<usize>();
    let mut roles=0u64;
    for role in assets.roles(){cpu=cpu.checked_add(sop_render::city_avatars::source_police_people_cpu_capacity_bytes(role,PRIMARY)?).context("Native Police coordinator CPU")?;roles=roles.checked_add(r.source_police_people_gpu_bytes(role,PRIMARY)?.total()).context("Native Police roles GPU")?;}
    let poses=(2*PRIMARY*sop_render::city_avatars::PACKED_POSE_BYTES)as u64;
    ensure!(roles.checked_add(poses).is_some_and(|n|n<=64*1024*1024),"whole actual Police role family/recurring Queue guard");
    let resident=r.police_cars_gpu_bytes(&assets.bodies)?.checked_add(roles).context("Native Police current GPU")?;
    let recurring=r.police_cars_queue_bytes().checked_add(poses).context("Native Police recurring writes")?;
    let Some(cpu)=cache.reserve_temporary_cpu(cpu)else{return Ok(None);};
    let recurring_bytes=usize::try_from(recurring)?;
    let total=usize::try_from(resident)?.checked_add(recurring_bytes).context("Native full Police actual total GPU")?;
    let Some(mut resident)=funding.reserve(total)else{return Ok(None);};
    let recurring=resident.split_owned(recurring_bytes)?;
    Ok(Some(Self{cpu,resident,recurring,pending:Arc::default(),failed_upload:None}))
 }
 pub async fn prepare(&mut self,funding:&mut crate::streaming::ActorFunding<'_>,r:&mut Renderer,assets:&Assets)->Result<bool>{
    ensure!(self.failed_upload.is_none(),"failed Police upload remains owned until device retirement");
    if !r.police_cars_ready(&assets.bodies){
        let bytes=usize::try_from(r.police_cars_gpu_bytes(&assets.bodies)?)?;
        let Some(upload)=funding.reserve(bytes)else{return Ok(false);};self.failed_upload=Some(upload);
        let _phase = crate::native_cpu_phase("prepare_police_cars_gpu");
        let prepared=r.prepare_police_cars(&assets.bodies).await;
        r.wait_source_preparation().await?;
        let ready=prepared?;r.install_police_cars(ready,&assets.bodies)?;self.failed_upload=None;
    }
    for role in assets.roles(){if !r.source_police_people_ready_for(&role.source,PRIMARY){
        let bytes=usize::try_from(r.source_police_people_gpu_bytes(role,PRIMARY)?.total())?.checked_add(std::mem::size_of::<sop_world::models::avatar::AvatarUniform>()).context("Native Police actual uniform upload")?;
        let Some(upload)=funding.reserve(bytes)else{return Ok(false);};self.failed_upload=Some(upload);
        let _phase = crate::native_cpu_phase("prepare_source_police_people_gpu");
        let prepared=r.prepare_source_police_people(role,PRIMARY).await;
        r.wait_source_preparation().await?;
        let ready=prepared?;ensure!(ready.retained_cpu_bytes()<=sop_render::city_avatars::source_police_people_cpu_capacity_bytes(role,PRIMARY)?,"Native actual full officer coordinator");
        r.install_police_people(ready,&role.source)?;self.failed_upload=None;
    }}
    Ok(true)
 }
 pub fn bytes(&self)->(usize,usize,usize,usize){(self.cpu.bytes(),self.resident.bytes(),self.recurring.bytes(),self.failed_upload.as_ref().map_or(0,TemporaryGpu::bytes))}
}

// The first packet uses the permanent allowance. Overlapping packets must
// independently retain a full Cache credit until their Queue callback.
type PendingPackets = Arc<Mutex<Packets<wgpu::SubmissionIndex>>>;

#[derive(Default)]
enum Slot<T> {
    #[default]
    Free,
    Writing,
    Submitted(u64,T),
}
struct Packets<T> {
    slots: [Slot<T>;3],
    sequence: u64,
}
impl<T> Default for Packets<T> {
    fn default() -> Self {
        Self { slots: Default::default(), sequence: 0 }
    }
}
impl<T> Packets<T> {
    fn claim<P>(&mut self, fund: impl FnOnce()->Option<P>) -> Option<(usize,Option<P>)> {
        let index = self.slots.iter().position(|s|matches!(s,Slot::Free))?;
        let credit = if index == 0 { None } else { Some(fund()?) };
        self.slots[index] = Slot::Writing;
        Some((index,credit))
    }
    fn sent(&mut self, index: usize, fence: T) {
        debug_assert!(matches!(self.slots[index],Slot::Writing));
        self.sequence = self.sequence.checked_add(1).expect("police packet sequence exhausted");
        self.slots[index] = Slot::Submitted(self.sequence,fence);
    }
    fn oldest(&self) -> Option<&T> {
        self.slots.iter().filter_map(|s| match s {
            Slot::Submitted(order,fence)=>Some((order,fence)),
            _=>None,
        }).min_by_key(|s| s.0).map(|s|s.1)
    }
}

pub(super) struct Packet {
    queue: wgpu::Queue,
    pending: PendingPackets,
    slot: usize,
    extra: Option<TemporaryGpu>,
}

impl Credit {
    pub(super) fn begin_packet<T>(
        &self,
        renderer: &Renderer,
        cache: &Cache<T>,
        air: Option<&AirCredit>,
        runtime: &tokio::runtime::Runtime,
    ) -> Result<Packet> {
        let bytes = self.recurring.bytes()
            .checked_add(air.map_or(0, |a| a.recurring.bytes()))
            .context("police packet size")?;
        let claim = || self.pending.lock().unwrap().claim(||cache.reserve_temporary_gpu(bytes));
        let mut slot = claim();
        if slot.is_none() {
            // Dispatch already completed callbacks without issuing a new
            // submission. Never poll a device with the callback mutex held.
            renderer.poll_device_loss()?;
            slot = claim();
        }
        if slot.is_none() {
            let _wait = crate::native_cpu_phase("police_packet_wait");
            let oldest = self.pending.lock().unwrap().oldest().cloned();
            if let Some(submission) = oldest {
                renderer.device.poll(wgpu::PollType::Wait {
                    submission_index: Some(submission),
                    timeout: Some(std::time::Duration::from_secs(30)),
                })?;
                renderer.poll_device_loss()?;
            }
            slot = claim();
            if slot.is_none() {
                // A concurrent submit can attach the callback to later work,
                // or the Cache may need the permanent slot to be free.
                runtime.block_on(renderer.wait_source_preparation())?;
                slot = claim();
            }
        }
        let (slot,extra) = slot.context("police writes still pending")?;
        Ok(Packet { queue:renderer.queue.clone(),pending:self.pending.clone(),slot,extra })
    }
}

impl Drop for Packet {
    fn drop(&mut self) {
        let pending = self.pending.clone();
        let extra = self.extra.take();
        let slot = self.slot;
        let fence = self.queue.submit([]);
        pending.lock().unwrap().sent(slot,fence);
        self.queue.on_submitted_work_done(move || {
            drop(extra);
            pending.lock().unwrap().slots[slot] = Slot::Free;
        });
    }
}
#[cfg(test)]
mod packet_tests {
    use super::*;
    #[test]
    fn only_a_completed_slot_can_be_reused() {
        let mut queue=Packets::default();
        for i in 0..3 {
            let (index,credit)=queue.claim(||Some(i)).unwrap();
            assert_eq!(i,index);
            assert_eq!(credit,(i!=0).then_some(i));
            queue.sent(index,10+i);
        }
        assert!(queue.claim::<()>(||panic!()).is_none());
        assert_eq!(queue.oldest(),Some(&10));
        queue.slots[0]=Slot::Free;
        assert_eq!(queue.claim::<()>(||panic!()),Some((0,None)));
        queue.sent(0,13);
        assert_eq!(queue.oldest(),Some(&11));
        queue.slots[1]=Slot::Free;
        assert!(queue.claim::<()>(||None).is_none());
        assert_eq!(queue.claim(||Some(11)),Some((1,Some(11))));
    }
}

/// A replacement Air bank retains old+candidate residents and both real packet
/// envelopes until publication/ACK. The caller's existing CPU loan stays live.
pub struct AirCredit{resident:TemporaryGpu,recurring:TemporaryGpu,pub failed_upload:Option<TemporaryGpu>}
impl AirCredit{
 pub fn reserve<T>(cache:&Cache<T>,r:&Renderer,source:&sop_world::models::police_air::PreparedPoliceAir,capacity:usize)->Result<Self>{
    let bytes=usize::try_from(r.police_air_gpu_bytes(source,capacity)?)?;
    let resident=cache.reserve_temporary_gpu(bytes).context("Native actual Air candidate GPU")?;
    let recurring=cache.reserve_temporary_gpu(usize::try_from(r.police_air_queue_bytes(source,capacity)?)?).context("Native Air recurring packet credit")?;
    let upload=cache.reserve_temporary_gpu(bytes).context("Native actual Air immutable upload")?;
    Ok(Self{resident,recurring,failed_upload:Some(upload)})
 }
 pub fn bytes(&self)->(usize,usize,usize){(self.resident.bytes(),self.recurring.bytes(),self.failed_upload.as_ref().map_or(0,TemporaryGpu::bytes))}
}
