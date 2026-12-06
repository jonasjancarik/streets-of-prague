//! Same-model role-room growth in the existing Source worker slot.
use super::*;
use std::mem::size_of;

#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub(super) struct PeopleKey{pub epoch:u64,pub member:usize,pub capacity:usize}
pub(super) struct PeopleWork{
    request:sop_render::city_avatars::PolicePoseRoomRequest,
    quote:sop_render::city_avatars::PolicePoseRoomBytes,
    upload:ActorUpload,
}
pub(super) struct PeopleFinished{
    // Resources precede their retained candidate credit on every drop path.
    ready:sop_render::city_avatars::ReadyPolicePoseRoom,
    quote:sop_render::city_avatars::PolicePoseRoomBytes,
    upload:ActorUpload,
}
impl PeopleWork{
    pub async fn run(self)->Result<PeopleFinished>{
        let upload=self.upload;let quote=self.quote;let request=self.request;
        let ready=request.run().await?;
        let upload=upload.retained_people(&ready)?;
        Ok(PeopleFinished{ready,quote,upload})
    }
}
impl State{
    pub(super) fn police_people_job(&mut self,renderer:&sop_render::Renderer)->Result<Option<(PeopleKey,TemporaryCpu,PeopleWork)>>{
        let Some(city)=self.traffic.as_mut()else{return Ok(None)};
        let Some(police)=city.wanted.police_mut()else{return Ok(None)};
        let capacity=crate::police::pose_room(police.owner.actor_obligations(),city.runtime.traffic.police_ids().capacity())?;
        let owner=self.physics.as_ref().and_then(|p|p.owner.as_ref()).context("same Police CPU picture body owner")?;
        let count=crate::native_police_view::View::body_count(&police.owner,&city.runtime.traffic,&owner.motion)
            +usize::from(owner.player.source_police_taken());
        let cars=crate::police::body_room(count,city.runtime.traffic.police_ids().capacity())?;
        if let Err(error)=police.view.reserve_source_room(city.roads.drive.budget(),cars,capacity){
            if error==sop_core::network::NetworkError::Limit("retained graph budget"){city.wait=Some("same_graph_police_cpu_picture");self.cold_wait=true;return Ok(None);}
            return Err(error.into());
        }
        let roles=police.owner.assets().roles();
        let Some((member,role))=roles.iter().enumerate().find(|(_,r)|!renderer.source_police_people_has_room(&r.source,capacity))else{return Ok(None)};
        if !self.actor_frame.as_ref().is_none_or(|f|f.done.load(Ordering::Acquire)){return Ok(None);}
        let quote=renderer.source_police_pose_room_bytes(&role.source,capacity)?;
        let cpu=quote.candidate_cpu.checked_add(size_of::<PeopleWork>()+size_of::<PeopleFinished>()).context("Police role candidate ownership")?;
        let Some(permit)=self.cache.reserve_temporary_cpu(cpu)else{city.wait=Some("same_cache_police_people_cpu");self.cold_wait=true;return Ok(None)};
        let peak=quote.candidate_gpu.checked_add(quote.queue_gpu).context("Police role candidate/Queue")?;
        let growth=quote.resident_growth.checked_add(quote.recurring_growth).context("Police role retained/recurring growth")?;
        let Some(upload)=ActorUpload::try_new(&self.cache,renderer,usize::try_from(peak.max(growth))?)else{city.wait=Some("same_cache_police_people_gpu_queue");self.cold_wait=true;return Ok(None)};
        let request=renderer.request_source_police_pose_room(&role.source,capacity)?;
        Ok(Some((PeopleKey{epoch:city.epoch,member,capacity},permit,PeopleWork{request,quote,upload})))
    }
    pub(super) fn finish_police_people(&mut self,key:PeopleKey,mut finished:PeopleFinished,renderer:&mut sop_render::Renderer)->Result<()>{
        let police=self.traffic.as_ref().filter(|c|c.epoch==key.epoch).and_then(|c|c.wanted.police()).context("same Police role epoch")?;
        let roles=police.owner.assets().roles();
        let role=roles.get(key.member).context("same Police role member")?;
        ensure!(key.capacity>self.police_people_capacity[key.member],"same pending Police role room");
        let quote=finished.quote;
        let added=usize::try_from(quote.resident_growth.checked_add(quote.recurring_growth).context("Police role growth")?)?;
        let loan=self.actor_loan.as_mut().context("same actor resident owner")?;
        let total=loan.bytes().checked_add(added).context("Police role retained transfer")?;
        let transfer=loan.prepare_transfer(finished.upload.gpu_credit()?,total)?;
        renderer.install_source_police_pose_room(&role.source,finished.ready)?;
        transfer.publish();
        self.actor_gpu+=usize::try_from(quote.resident_growth)?;
        self.police_gpu+=usize::try_from(quote.resident_growth)?;
        self.actor_queue+=usize::try_from(quote.recurring_growth)?;
        self.police_people_capacity[key.member]=key.capacity;
        ensure!(usize::try_from(renderer.actor_queue_bytes())?==self.actor_queue,"Police role actual recurring Queue invoice");
        Ok(())
    }
}
