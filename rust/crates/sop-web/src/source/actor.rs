//! Same-cache actor upload owners. A failed preparation retains its Queue
//! credit until the real callback; dropping a Rust future is not GPU completion.
use anyhow::{Context,Result};
use sop_world::{streaming::{Cache,TemporaryCpu,TemporaryGpu},tile_job::PreparedTile};
use std::{mem::size_of,sync::{Arc,atomic::{AtomicBool,AtomicUsize,Ordering}}};

pub(crate) struct Upload {
    loan:Option<(TemporaryCpu,TemporaryGpu)>,
    queue:wgpu::Queue,
    acknowledged:bool,
}
impl Upload {
    pub fn new(cache:&Cache<PreparedTile>,renderer:&sop_render::Renderer,bytes:usize)->Result<Self>{
        Ok(Self{loan:Some(upload_credit(cache,bytes)?),queue:renderer.queue.clone(),acknowledged:false})
    }
    pub(super) fn try_new(cache:&Cache<PreparedTile>,renderer:&sop_render::Renderer,bytes:usize)->Option<Self>{
        let cpu=cache.reserve_temporary_cpu(2*size_of::<Upload>()+2*size_of::<usize>())?;
        let gpu=cache.reserve_temporary_gpu(bytes)?;
        Some(Self{loan:Some((cpu,gpu)),queue:renderer.queue.clone(),acknowledged:false})
    }
    pub async fn acknowledged(mut self,renderer:&sop_render::Renderer)->Result<()>{
        renderer.wait_source_preparation().await?;
        self.loan=None;
        Ok(())
    }
    pub fn acknowledged_air(mut self,ready:&sop_render::police_air::ReadyAirPoseRoom)->Result<()>{
        anyhow::ensure!(ready.acknowledges(&self.queue),"actual aircraft upload Queue receipt");
        self.loan=None;Ok(())
    }
    pub fn retained_stops(mut self,ready:&sop_render::stop_signs::ReadyStopSigns)->Result<Self>{
        anyhow::ensure!(ready.acknowledges(&self.queue),"actual StopSign upload Queue receipt");self.acknowledged=true;Ok(self)
    }
    pub fn retained_metro_markers(mut self,ready:&sop_render::metro_markers::ReadyMetroMarkers)->Result<Self>{
        anyhow::ensure!(ready.acknowledges(&self.queue),"actual Metro marker upload Queue receipt");self.acknowledged=true;Ok(self)
    }
    pub fn retained_metro_ride(mut self,ready:&sop_render::metro_ride::ReadyMetroRide)->Result<Self>{
        anyhow::ensure!(ready.acknowledges(&self.queue),"actual Metro ride upload Queue receipt");self.acknowledged=true;Ok(self)
    }
    /// ACK does not retire a still-owned candidate bank. Keep its full credit
    /// through Source-result waiting and old-bank replacement/publication.
    pub fn retained_people(mut self,ready:&sop_render::city_avatars::ReadyPolicePoseRoom)->Result<Self>{
        anyhow::ensure!(ready.acknowledges(&self.queue),"actual Police pose upload Queue receipt");self.acknowledged=true;Ok(self)
    }
    pub(super) fn gpu_credit(&mut self)->Result<&mut TemporaryGpu>{Ok(&mut self.loan.as_mut().context("actual retained candidate credit")?.1)}
}
fn upload_credit(cache:&Cache<PreparedTile>,bytes:usize)->Result<(TemporaryCpu,TemporaryGpu)>{
        // Current guard plus the completion closure's moved loans/Queue handle.
        // Opaque backend allocation remains outside this logical owner invoice.
        let cpu=cache.reserve_temporary_cpu(2*size_of::<Upload>()+2*size_of::<usize>()).context("actor upload callback ownership")?;
        let gpu=cache.reserve_temporary_gpu(bytes).context("actual actor immutable upload overlap")?;
        Ok((cpu,gpu))
}
impl Drop for Upload {
    fn drop(&mut self){
        if let Some(loan)=self.loan.take(){
            if self.acknowledged{drop(loan);return;}
            // Also covers error/cancellation after only part of a family was
            // created. Submit pending writes before installing their callback.
            self.queue.submit([]);
            self.queue.on_submitted_work_done(move||drop(loan));
        }
    }
}

pub(super) struct Flight {
    pub done:AtomicBool,
    _credit:TemporaryCpu,
    accounted:Arc<AtomicUsize>,
}
impl Flight {
    pub(crate) const CPU_BYTES:usize=size_of::<Self>()+2*size_of::<usize>()+size_of::<Arc<Self>>()+2*size_of::<usize>();
    pub fn new(cache:&Cache<PreparedTile>,accounted:&Arc<AtomicUsize>)->Result<Arc<Self>>{
        let credit=cache.reserve_temporary_cpu(Self::CPU_BYTES).context("actor frame receipt and completion callback")?;
        accounted.fetch_add(credit.bytes(),Ordering::AcqRel);
        Ok(Arc::new(Self{done:AtomicBool::new(false),_credit:credit,accounted:Arc::clone(accounted)}))
    }
    pub fn submit(this:&Arc<Self>,queue:&wgpu::Queue){
        let receipt=Arc::clone(this);
        queue.submit([]);
        queue.on_submitted_work_done(move||receipt.done.store(true,Ordering::Release));
    }
}
impl Drop for Flight {
    fn drop(&mut self){self.accounted.fetch_sub(self._credit.bytes(),Ordering::AcqRel);}
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::Budget;

    #[test]
    fn acknowledged_candidate_keeps_overlap_until_same_cache_install_transfer(){
        let cache=Cache::<PreparedTile>::new(Budget{tiles:1,jobs:1,cpu_bytes:4096,gpu_bytes:1024}).unwrap();
        let mut current=cache.reserve_temporary_gpu(600).unwrap();
        let (cpu,mut candidate)=upload_credit(&cache,400).unwrap();
        // ACK alone does not destroy a ready candidate waiting for Source_finish.
        assert_eq!(cache.counts().external_gpu_bytes,1000);
        assert!(cache.reserve_temporary_gpu(25).is_none());
        drop(current.prepare_transfer(&mut candidate,800).unwrap());
        assert_eq!(current.bytes(),600); // refused/cancelled publication leaves it intact
        assert_eq!(candidate.bytes(),400);
        current.prepare_transfer(&mut candidate,800).unwrap().publish();
        assert_eq!(cache.counts().external_gpu_bytes,1000); // transfer has no refund gap
        assert_eq!(current.bytes(),800);
        assert_eq!(candidate.bytes(),200);
        // New bank installed and old bank retired; only then release ACKed copy.
        drop(candidate);drop(cpu);
        assert_eq!(cache.counts().external_gpu_bytes,800);
        drop(current);
        assert_eq!(cache.counts().external_gpu_bytes,0);
    }

    #[test]
    fn stage_refusal_and_cancelled_callback_never_release_surviving_residents(){
        let cache=Cache::<PreparedTile>::new(Budget{tiles:1,jobs:1,cpu_bytes:4096,gpu_bytes:1024}).unwrap();
        let resident=cache.reserve_temporary_gpu(600).unwrap();
        let stage=upload_credit(&cache,400).unwrap();
        let cpu=cache.counts().cpu_bytes;
        assert!(upload_credit(&cache,25).is_err());
        assert_eq!(cache.counts().cpu_bytes,cpu);
        assert_eq!(cache.counts().external_gpu_bytes,1000);
        // Same move as Upload::drop's genuine callback: source cancellation
        // cannot release the copy before the completion owner is consumed.
        let completion=move||drop(stage);
        assert_eq!(cache.counts().external_gpu_bytes,1000);
        completion();
        assert_eq!(cache.counts().external_gpu_bytes,600);
        assert_eq!(cache.counts().cpu_bytes,0);
        drop(resident);
        assert_eq!(cache.counts().external_gpu_bytes,0);
    }

    #[test]
    fn cancelled_frame_keeps_callback_credit_and_old_completion_cannot_signal_recovery(){
        let cache=Cache::<PreparedTile>::new(Budget{tiles:1,jobs:1,cpu_bytes:1024,gpu_bytes:1024}).unwrap();
        let accounted=Arc::new(AtomicUsize::new(0));
        let old=Flight::new(&cache,&accounted).unwrap();
        let bytes=cache.counts().cpu_bytes;
        assert!(bytes>size_of::<Flight>());
        let callback=Arc::clone(&old);
        drop(old); // cancelled host/current device owner
        assert_eq!(cache.counts().cpu_bytes,bytes);
        let replacement=Flight::new(&cache,&accounted).unwrap();
        assert_eq!(cache.counts().cpu_bytes,2*bytes);
        assert_eq!(accounted.load(Ordering::Acquire),2*bytes);
        callback.done.store(true,Ordering::Release);
        assert!(!replacement.done.load(Ordering::Acquire));
        drop(callback);
        assert_eq!(cache.counts().cpu_bytes,bytes);
        drop(replacement);
        assert_eq!(cache.counts().cpu_bytes,0);
        assert_eq!(accounted.load(Ordering::Acquire),0);
        let tiny=Cache::<PreparedTile>::new(Budget{tiles:1,jobs:1,cpu_bytes:1,gpu_bytes:1}).unwrap();
        assert!(Flight::new(&tiny,&accounted).is_err());
        assert_eq!(tiny.counts().cpu_bytes,0);
    }
}
