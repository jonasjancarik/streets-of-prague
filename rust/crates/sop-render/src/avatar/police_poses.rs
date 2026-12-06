//! A cold, same-model pose-room replacement. No immutable mesh, image, shader,
//! model bank, controller or actor is reconstructed to enlarge the pose rows.
use super::*;

pub struct ReadyPolicePoseRoom {
    owner:ModelIdentity,
    renderer:Arc<()>,
    scene:Option<SceneOwner>,
    previous:usize,
    pose:crate::road_pose::Bank,
    bind:wgpu::BindGroup,
    frame:Frame,
}
#[derive(Clone,Copy,Debug)]
pub struct PolicePoseRoomBytes {
    pub candidate_gpu:u64,
    pub queue_gpu:u64,
    pub candidate_cpu:usize,
}
fn pose_bytes(mode:crate::road_pose::Mode,capacity:usize)->u64{
    if mode==crate::road_pose::Mode::Storage{(capacity*PACKED_POSE_BYTES)as u64}else{crate::road_pose::avatar::bytes(capacity)as u64}
}
impl Renderer {
    /// Actual current+candidate+Queue family guard, before the caller reserves
    /// these same-cache bytes and invokes preparation. Existing assets alias.
    pub fn source_police_pose_room_bytes(&self,source:&AvatarSource,capacity:usize)->Result<PolicePoseRoomBytes>{
        ensure!((1..=MAX_ROLE_INSTANCES).contains(&capacity),"actual primary Police pose room");
        let member=police_member(source)?;
        let current=self.police_people[member].as_ref().context("same Police role bank absent")?;
        current.check(self)?;
        ensure!(current.owns(source)&&capacity>current.frame.status.capacity,"Police pose growth actual model/room");
        let mode=crate::road_pose::Mode::for_renderer(self);
        let bytes=pose_bytes(mode,capacity);
        let limits=self.device.limits();
        ensure!(bytes<=limits.max_buffer_size&&(mode!=crate::road_pose::Mode::Storage||bytes<=limits.max_storage_buffer_binding_size),"actual Police pose device room");
        let resident=self.police_people.iter().flatten().map(ReadyCityAvatars::retained_bytes).sum::<u64>();
        // Preparation copies exactly the accepted prefix, never uninitialised
        // capacity. Portable row padding covers the real mapped-copy envelope.
        let copied=(current.frame.packed.len()*PACKED_POSE_BYTES)as u64;
        let queue=if copied==0{0}else{crate::road_pose::Bank::padded_bytes(copied,mode)?};
        ensure!(resident.checked_add(bytes).and_then(|n|n.checked_add(queue)).is_some_and(|n|n<=super::super::MAX_AVATAR_GPU_BYTES as u64),"whole Police roles current/candidate/Queue ceiling");
        Ok(PolicePoseRoomBytes{candidate_gpu:bytes,queue_gpu:queue,candidate_cpu:size_of::<ReadyPolicePoseRoom>()+capacity*(size_of::<Packed>()+2*size_of::<u64>())+size_of::<wgpu::BindGroupLayout>()})
    }
    pub async fn prepare_source_police_pose_room(&self,source:&AvatarSource,capacity:usize)->Result<ReadyPolicePoseRoom>{
        let bytes=self.source_police_pose_room_bytes(source,capacity)?;
        let old=self.police_people[police_member(source)?].as_ref().context("actual Police role bank")?;
        let mode=crate::road_pose::Mode::for_renderer(self);
        let validation=self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let oom=self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let pose=if mode==crate::road_pose::Mode::Storage{
            crate::road_pose::Bank::from_storage(self.device.create_buffer(&wgpu::BufferDescriptor{label:Some("same Police expanded pose rows"),size:bytes.candidate_gpu,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}))
        }else{crate::road_pose::Bank::new(&self.device,"same Police expanded Uint rows",bytes.candidate_gpu,mode)?};
        let layout=old.legacy[0].get_bind_group_layout(1);
        let bind=self.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("same Police expanded pose binding"),layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:pose.binding()}]});
        let mut frame=Frame::role(capacity)?;
        frame.packed.extend_from_slice(&old.frame.packed);
        frame.ids.extend_from_slice(&old.frame.ids);
        frame.identity_scratch.extend_from_slice(&old.frame.identity_scratch);
        frame.status=old.frame.status;frame.status.capacity=capacity;
        if !frame.packed.is_empty(){pose.write(&self.queue,bytemuck::cast_slice(&frame.packed));}
        let oom=oom.pop();let validation=validation.pop();
        self.wait_source_preparation().await?;
        if let Some(error)=oom.await.or(validation.await){anyhow::bail!("Police pose room preparation: {error}");}
        old.check(self)?;
        Ok(ReadyPolicePoseRoom{owner:old.owner.clone(),renderer:Arc::clone(&old.renderer),scene:old.scene.clone(),previous:old.frame.status.capacity,pose,bind,frame})
    }
    pub fn install_source_police_pose_room(&mut self,source:&AvatarSource,ready:ReadyPolicePoseRoom)->Result<()> {
        let member=police_member(source)?;
        let old=self.police_people[member].as_ref().context("same Police role for publication")?;
        old.check(self)?;
        ensure!(old.owns(source)&&source.owns(&ready.owner)&&Arc::ptr_eq(&old.renderer,&ready.renderer)&&old.frame.status.capacity==ready.previous,"Police pose candidate owner/room changed");
        match(&old.scene,&ready.scene){(None,None)=>{},(Some(a),Some(b))=>ensure!(Arc::ptr_eq(&a.token,&b.token)&&a.generation==b.generation&&a.profile==b.profile&&a.samples==b.samples,"Police pose candidate scene changed"),_=>anyhow::bail!("Police pose candidate scene profile changed")}
        ensure!(old.frame.ids==ready.frame.ids&&bytemuck::cast_slice::<Packed,u8>(&old.frame.packed)==bytemuck::cast_slice::<Packed,u8>(&ready.frame.packed),"Police accepted picture changed before pose publication");
        let old=self.police_people[member].as_mut().expect("validated Police pose owner");
        old.pose=ready.pose;old.bind=ready.bind;old.frame=ready.frame;
        Ok(())
    }
}
