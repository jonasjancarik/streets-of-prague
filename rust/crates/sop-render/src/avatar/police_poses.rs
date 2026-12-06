//! A cold, same-model pose-room replacement. No immutable mesh, image, shader,
//! model bank, controller or actor is reconstructed to enlarge the pose rows.
use super::*;

pub struct ReadyPolicePoseRoom {
    #[cfg(not(target_arch="wasm32"))]
    coarse_bind:Option<wgpu::BindGroup>,
    owner:ModelIdentity,
    renderer:Arc<()>,
    scene:Option<SceneOwner>,
    previous:usize,
    pose:crate::road_pose::Bank,
    bind:wgpu::BindGroup,
    frame:Frame,
    acknowledged:wgpu::Queue,
}
pub struct PolicePoseRoomRequest {
    #[cfg(not(target_arch="wasm32"))]
    coarse:Option<(wgpu::BindGroupLayout,wgpu::Texture,wgpu::Texture)>,
    owner:ModelIdentity,renderer:Arc<()>,scene:Option<SceneOwner>,previous:usize,frame:Frame,
    device:wgpu::Device,queue:wgpu::Queue,loss:crate::device_loss::DeviceLossState,lighting:Arc<()>,
    layout:wgpu::BindGroupLayout,bytes:u64,mode:crate::road_pose::Mode,
}
impl ReadyPolicePoseRoom {
    pub fn acknowledges(&self,queue:&wgpu::Queue)->bool{self.acknowledged==*queue}
}
#[derive(Clone,Copy,Debug)]
pub struct PolicePoseRoomBytes {
    pub candidate_gpu:u64,
    pub queue_gpu:u64,
    pub candidate_cpu:usize,
    pub resident_growth:u64,
    pub recurring_growth:u64,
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
        let growth=bytes.checked_sub(pose_bytes(mode,current.frame.status.capacity)).context("Police actual pose growth")?;
        Ok(PolicePoseRoomBytes{candidate_gpu:bytes,queue_gpu:queue,candidate_cpu:SHARED_POSE_CPU_BYTES+size_of::<ReadyPolicePoseRoom>()+size_of::<PolicePoseRoomRequest>()+capacity*(size_of::<Packed>()+2*size_of::<u64>())+size_of::<wgpu::BindGroupLayout>(),resident_growth:growth,recurring_growth:growth})
    }
    pub async fn prepare_source_police_pose_room(&self,source:&AvatarSource,capacity:usize)->Result<ReadyPolicePoseRoom>{
        self.request_source_police_pose_room(source,capacity)?.run().await
    }
    /// Owned Source-slot work: caller prepays current+candidate+Queue and CPU
    /// before this request allocates its snapshot. Existing model assets alias.
    pub fn request_source_police_pose_room(&self,source:&AvatarSource,capacity:usize)->Result<PolicePoseRoomRequest>{
        let bytes=self.source_police_pose_room_bytes(source,capacity)?;
        let old=self.police_people[police_member(source)?].as_ref().context("actual Police role bank")?;
        let mode=crate::road_pose::Mode::for_renderer(self);
        let mut frame=Frame::role(capacity)?;
        frame.packed.extend_from_slice(&old.frame.packed);
        frame.ids.extend_from_slice(&old.frame.ids);
        frame.identity_scratch.extend_from_slice(&old.frame.identity_scratch);
        frame.status=old.frame.status;frame.status.capacity=capacity;
        #[cfg(not(target_arch="wasm32"))]
        {frame.simple=old.frame.simple;}
        Ok(PolicePoseRoomRequest{#[cfg(not(target_arch="wasm32"))]coarse:old.coarse.as_ref().map(crate::simple_people::role::Role::binding_inputs),owner:old.owner.clone(),renderer:Arc::clone(&old.renderer),scene:old.scene.clone(),previous:old.frame.status.capacity,frame,
            device:self.device.clone(),queue:self.queue.clone(),loss:self.device_loss.clone(),lighting:self.lighting_owner.clone(),layout:old.legacy[0].get_bind_group_layout(1),bytes:bytes.candidate_gpu,mode})
    }
    pub fn install_source_police_pose_room(&mut self,source:&AvatarSource,ready:ReadyPolicePoseRoom)->Result<()> {
        let member=police_member(source)?;
        let old=self.police_people[member].as_ref().context("same Police role for publication")?;
        old.check(self)?;
        ensure!(old.owns(source)&&source.owns(&ready.owner)&&Arc::ptr_eq(&old.renderer,&ready.renderer)&&old.frame.status.capacity==ready.previous,"Police pose candidate owner/room changed");
        match(&old.scene,&ready.scene){(None,None)=>{},(Some(a),Some(b))=>ensure!(Arc::ptr_eq(&a.token,&b.token)&&a.generation==b.generation&&a.profile==b.profile&&a.samples==b.samples,"Police pose candidate scene changed"),_=>anyhow::bail!("Police pose candidate scene profile changed")}
        ensure!(old.frame.ids==ready.frame.ids&&bytemuck::cast_slice::<Packed,u8>(&old.frame.packed)==bytemuck::cast_slice::<Packed,u8>(&ready.frame.packed),"Police accepted picture changed before pose publication");
        let old=self.police_people[member].as_mut().expect("validated Police pose owner");
        old.pose=SharedPose::new(ready.pose);old.bind=ready.bind;old.frame=ready.frame;
        #[cfg(not(target_arch="wasm32"))]
        if let Some(bind)=ready.coarse_bind{old.coarse.as_mut().expect("same role coarse candidate").install_binding(bind);}
        Ok(())
    }
}
impl PolicePoseRoomRequest {
    pub async fn run(self)->Result<ReadyPolicePoseRoom>{
        let Self{#[cfg(not(target_arch="wasm32"))]coarse,owner,renderer,scene,previous,frame,device,queue,loss,lighting,layout,bytes,mode}=self;
        loss.poll_and_check(&device,&lighting)?;
        let validation=device.push_error_scope(wgpu::ErrorFilter::Validation);
        let oom=device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let pose=if mode==crate::road_pose::Mode::Storage{
            crate::road_pose::Bank::from_storage(device.create_buffer(&wgpu::BufferDescriptor{label:Some("same Police expanded pose rows"),size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}))
        }else{crate::road_pose::Bank::new(&device,"same Police expanded Uint rows",bytes,mode)?};
        let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("same Police expanded pose binding"),layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:pose.binding()}]});
        #[cfg(not(target_arch="wasm32"))]
        let coarse_bind=coarse.map(|(layout,positions,normals)|crate::simple_people::role::Role::binding_device(&device,&layout,&pose,&positions,&normals));
        if !frame.packed.is_empty(){pose.write(&queue,bytemuck::cast_slice(&frame.packed));}
        let oom=oom.pop();let validation=validation.pop();
        crate::gpu_ready::wait(&device,&queue,queue.submit([]),&loss,&lighting,std::time::Duration::from_secs(30),"same Police pose room preparation").await?;
        if let Some(error)=oom.await.or(validation.await){anyhow::bail!("Police pose room preparation: {error}");}
        loss.poll_and_check(&device,&lighting)?;
        Ok(ReadyPolicePoseRoom{#[cfg(not(target_arch="wasm32"))]coarse_bind,owner,renderer,scene,previous,pose,bind,frame,acknowledged:queue})
    }
}

#[cfg(test)]
mod tests{
    #[test]
    fn actual_police_room_transport_keeps_every_record_and_exact_cold_saving(){
        use crate::road_pose::Mode;
        assert_eq!(super::PACKED_POSE_BYTES,5392);
        for capacity in [8,16,32,64,128,256,512,1024]{
            let bytes=super::pose_bytes(Mode::UintTexture,capacity);
            assert!(bytes>=u64::try_from(capacity*super::PACKED_POSE_BYTES).unwrap());
            assert!(bytes.is_multiple_of(4096));
            assert_eq!(super::pose_bytes(Mode::Storage,capacity),u64::try_from(capacity*super::PACKED_POSE_BYTES).unwrap());
        }
        assert_eq!(2*(super::pose_bytes(Mode::UintTexture,1024)-super::pose_bytes(Mode::UintTexture,8)),10_952_704);
    }
}
