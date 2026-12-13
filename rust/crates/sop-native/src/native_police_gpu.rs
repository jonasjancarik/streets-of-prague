//! Actual Native full-Police resources use the SAME Cache as streamed pages.
//! Gpu declares these loans after Renderer: dead resources retire first.
use anyhow::{Context,Result,ensure};
use sop_render::Renderer;
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
use sop_world::streaming::{Cache,TemporaryCpu,TemporaryGpu};
use crate::native_police_assets::Assets;
const PRIMARY:usize=sop_render::police_cars::MAX_INSTANCES;
pub struct Credit{
    pending:Arc<AtomicUsize>,
    cpu:TemporaryCpu,
    resident:TemporaryGpu,
    recurring:TemporaryGpu,
    failed_upload:Option<TemporaryGpu>,
}
impl Credit{
 pub fn reserve(funding:&mut crate::streaming::ActorFunding<'_>,r:&Renderer,assets:&Assets)->Result<Option<Self>>{
    let cache=funding.cache;
    let mut cpu=sop_render::police_cars::cpu_preparation_bytes(&assets.bodies)+std::mem::size_of::<Self>()+std::mem::size_of::<AtomicUsize>()+2*std::mem::size_of::<usize>();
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
        let prepared=r.prepare_police_cars(&assets.bodies).await;
        r.wait_source_preparation().await?;
        let ready=prepared?;r.install_police_cars(ready,&assets.bodies)?;self.failed_upload=None;
    }
    for role in assets.roles(){if !r.source_police_people_ready_for(&role.source,PRIMARY){
        let bytes=usize::try_from(r.source_police_people_gpu_bytes(role,PRIMARY)?.total())?.checked_add(std::mem::size_of::<sop_world::models::avatar::AvatarUniform>()).context("Native Police actual uniform upload")?;
        let Some(upload)=funding.reserve(bytes)else{return Ok(false);};self.failed_upload=Some(upload);
        let prepared=r.prepare_source_police_people(role,PRIMARY).await;
        r.wait_source_preparation().await?;
        let ready=prepared?;ensure!(ready.retained_cpu_bytes()<=sop_render::city_avatars::source_police_people_cpu_capacity_bytes(role,PRIMARY)?,"Native actual full officer coordinator");
        r.install_police_people(ready,&role.source)?;self.failed_upload=None;
    }}
    Ok(true)
 }
 pub fn bytes(&self)->(usize,usize,usize,usize){(self.cpu.bytes(),self.resident.bytes(),self.recurring.bytes(),self.failed_upload.as_ref().map_or(0,TemporaryGpu::bytes))}
}

// The regular packet is prepaid for the lifetime of this renderer. A later
// picture can overlap it only while holding its own full Cache loan. Flush
// writes before registering the fence, including errors and held-camera replay.
pub(super) struct Packet {
    queue: wgpu::Queue,
    pending: Arc<AtomicUsize>,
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
        let count = self.pending.load(Ordering::Acquire);
        let mut extra = None;
        if count != 0 {
            if count < 3 {
                extra = cache.reserve_temporary_gpu(bytes);
            }
            if extra.is_none() {
                let _wait = crate::native_cpu_phase("police_packet_wait");
                runtime.block_on(renderer.wait_source_preparation())?;
                ensure!(self.pending.load(Ordering::Acquire) == 0, "police writes still pending");
            }
        }
        self.pending.fetch_add(1, Ordering::AcqRel);
        Ok(Packet {
            queue: renderer.queue.clone(),
            pending: self.pending.clone(),
            extra,
        })
    }
}

impl Drop for Packet {
    fn drop(&mut self) {
        let pending = self.pending.clone();
        let extra = self.extra.take();
        self.queue.submit([]);
        self.queue.on_submitted_work_done(move || {
            drop(extra);
            pending.fetch_sub(1, Ordering::AcqRel);
        });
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
