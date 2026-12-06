//! One actual retained-air picture transaction in the existing Source slot.
//! Old residents and their accepted rows survive every refusal/cancel/error.
use super::*;
use std::mem::size_of;

#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub(super) struct AirKey { pub epoch:u64, pub capacity:usize }
pub(super) struct AirWork {
    request:sop_render::police_air::AirPoseRoomRequest,
    quote:sop_render::police_air::AirPoseRoomBytes,
    upload:ActorUpload,
    resident:TemporaryGpu,
    coordinator:TemporaryCpu,
}
pub(super) struct AirFinished {
    ready:sop_render::police_air::ReadyAirPoseRoom,
    quote:sop_render::police_air::AirPoseRoomBytes,
    resident:TemporaryGpu,
    coordinator:TemporaryCpu,
}
impl AirWork {
    pub async fn run(self)->Result<AirFinished>{
        // Reverse local drop order keeps all candidate ownership through any
        // incomplete/error upload. Upload's Drop retains its own real ACK loan.
        let resident=self.resident;
        let coordinator=self.coordinator;
        let upload=self.upload;
        let quote=self.quote;
        let request=self.request;
        let ready=request.run().await?;
        upload.acknowledged_air(&ready)?;
        Ok(AirFinished{ready,quote,resident,coordinator})
    }
}
impl State {
    pub(super) fn police_air_job(&mut self,renderer:&sop_render::Renderer)->Result<Option<(AirKey,TemporaryCpu,AirWork)>>{
        let Some(city)=self.traffic.as_mut()else{return Ok(None)};
        let Some(police)=city.wanted.police()else{return Ok(None)};
        let Some(air)=police.owner.air()else{return Ok(None)};
        let capacity=air.draw_capacity();
        let model=&police.owner.assets().air;
        if renderer.police_air_ready(model,capacity){return Ok(None);}
        ensure!(capacity>self.police_air_capacity,"same Source aircraft pending growth");
        if !self.actor_frame.as_ref().is_none_or(|f|f.done.load(Ordering::Acquire)){return Ok(None);}
        let quote=renderer.police_air_pose_room_bytes(model,capacity)?;
        let cpu=quote.candidate_cpu.checked_add(size_of::<AirWork>()+size_of::<AirFinished>()).context("aircraft cold wrapper invoice")?;
        let Some(permit)=self.cache.reserve_temporary_cpu(cpu)else{city.wait=Some("same_cache_police_air_candidate_cpu");return Ok(None)};
        let permanent=self.police_air_cpu.as_ref().map_or(0,TemporaryCpu::bytes).checked_add(quote.coordinator_growth).context("aircraft retained coordinator invoice")?;
        let Some(coordinator)=self.cache.reserve_temporary_cpu(permanent)else{city.wait=Some("same_cache_police_air_retained_cpu");return Ok(None)};
        let growth=usize::try_from(quote.resident_growth.checked_add(quote.recurring_growth).context("aircraft current/recurring growth")?)?;
        let Some(resident)=self.cache.reserve_temporary_gpu(growth)else{city.wait=Some("same_cache_police_air_resident_queue");return Ok(None)};
        let upload=ActorUpload::new(&self.cache,renderer,usize::try_from(quote.candidate_gpu.checked_add(quote.queue_gpu).context("aircraft candidate/Queue copy")?)?)?;
        // Every allocation in the request follows the complete prepayment.
        let request=renderer.request_police_air_pose_room(model,capacity)?;
        Ok(Some((AirKey{epoch:city.epoch,capacity},permit,AirWork{request,quote,upload,resident,coordinator})))
    }
    pub(super) fn finish_police_air(&mut self,key:AirKey,mut finished:AirFinished,renderer:&mut sop_render::Renderer)->Result<()>{
        let police=self.traffic.as_ref().filter(|c|c.epoch==key.epoch).and_then(|c|c.wanted.police()).context("same Police aircraft epoch")?;
        ensure!(police.owner.air().is_some_and(|a|a.draw_capacity()==key.capacity),"same retained Source aircraft request");
        let quote=finished.quote;
        let added=usize::try_from(quote.resident_growth+quote.recurring_growth)?;
        let loan=self.actor_loan.as_mut().context("same actor resident owner")?;
        let total=loan.bytes().checked_add(added).context("aircraft resident transfer")?;
        let transfer=loan.prepare_transfer(&mut finished.resident,total)?;
        // Failed validation leaves old GPU, old counters and all actual policy
        // state untouched. This transfer publishes only after real replacement.
        renderer.install_police_air_pose_room(&police.owner.assets().air,finished.ready)?;
        transfer.publish();
        self.actor_gpu+=usize::try_from(quote.resident_growth)?;
        self.police_gpu+=usize::try_from(quote.resident_growth)?;
        self.actor_queue+=usize::try_from(quote.recurring_growth)?;
        self.police_air_capacity=key.capacity;
        self.police_air_cpu=Some(finished.coordinator); // old vectors have now been dropped
        ensure!(usize::try_from(renderer.actor_queue_bytes())?==self.actor_queue,"aircraft actual recurring Queue invoice");
        Ok(())
    }
}
