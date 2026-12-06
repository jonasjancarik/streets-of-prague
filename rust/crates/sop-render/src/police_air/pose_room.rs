//! A retained departing aircraft keeps its genuine picture. Growing that room
//! replaces only the typed poses/binding, sharing the existing mesh/materials.
//! This owned request may await Queue completion without borrowing a WebGame.
use super::*;

#[derive(Clone, Copy, Debug)]
pub struct AirPoseRoomBytes {
    pub candidate_cpu: usize,
    pub candidate_gpu: u64,
    pub queue_gpu: u64,
    pub resident_growth: u64,
    pub recurring_growth: u64,
    pub coordinator_growth: usize,
}
struct Picture {
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    previous: usize,
    sequence: u64,
    capacity: usize,
    rows: Vec<Packed>,
    draws: Vec<Draw>,
    ids: Vec<Key>,
}
pub struct AirPoseRoomRequest {
    picture: Picture,
    device: wgpu::Device,
    queue: wgpu::Queue,
    loss: crate::device_loss::DeviceLossState,
    lighting: Arc<()>,
    layout: wgpu::BindGroupLayout,
    bytes: u64,
    mode: crate::road_pose::Mode,
}
pub struct ReadyAirPoseRoom {
    picture: Picture,
    poses: crate::road_pose::Bank,
    bind: wgpu::BindGroup,
    acknowledged: wgpu::Queue,
}
impl ReadyAirPoseRoom {
    /// Minted only after this request's writes really completed. A different
    /// device/Queue cannot release an upload loan using this receipt.
    pub fn acknowledges(&self, queue: &wgpu::Queue) -> bool { self.acknowledged == *queue }
}
impl AirPoseRoomRequest {
    pub async fn run(self) -> Result<ReadyAirPoseRoom> {
        let Self { picture, device, queue, loss, lighting, layout, bytes, mode } = self;
        loss.poll_and_check(&device, &lighting)?;
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let poses = crate::road_pose::Bank::new_padded(&device, "retained Source aircraft pose room", bytes, mode)?;
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained Source aircraft pose binding"), layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: poses.binding() }],
        });
        if !picture.rows.is_empty() { poses.write(&queue, bytemuck::cast_slice(&picture.rows)); }
        let oom = oom.pop();
        let validation = validation.pop();
        crate::gpu_ready::wait(&device, &queue, queue.submit([]), &loss, &lighting,
            std::time::Duration::from_secs(30), "retained Source aircraft pose preparation").await?;
        if let Some(error) = oom.await.or(validation.await) { anyhow::bail!("Source aircraft pose room: {error}"); }
        loss.poll_and_check(&device, &lighting)?;
        Ok(ReadyAirPoseRoom { picture, poses, bind, acknowledged: queue })
    }
}
impl Renderer {
    /// Old rows remain owned while the candidate and its accepted-prefix Queue
    /// copy exist. The host must reserve all three before making this request.
    pub fn police_air_pose_room_bytes(&self, source: &PreparedPoliceAir, capacity: usize) -> Result<AirPoseRoomBytes> {
        let old = self.police_air.as_ref().context("actual retained aircraft picture")?;
        old.check(self)?;
        ensure!(source.owns(&old.asset) && capacity > old.capacity, "same actual aircraft growth");
        let row_count = capacity.checked_mul(groups(source)).context("Source aircraft row count")?;
        let raw = row_count.checked_mul(size_of::<Packed>()).context("Source aircraft pose bytes")?;
        let mode = crate::road_pose::Mode::for_renderer(self);
        let gpu = crate::road_pose::Bank::padded_bytes(raw as u64, mode)?;
        let limits = self.device.limits();
        ensure!(if mode == crate::road_pose::Mode::Storage {
            gpu <= limits.max_buffer_size && gpu <= limits.max_storage_buffer_binding_size
        } else { limits.max_sampled_textures_per_shader_stage >= 16 && gpu / 4096 <= u64::from(limits.max_texture_dimension_2d) }, "actual aircraft pose device room");
        let copied = old.rows.len().checked_mul(size_of::<Packed>()).context("Source aircraft accepted prefix")?;
        let queue = if copied == 0 { 0 } else { crate::road_pose::Bank::padded_bytes(copied as u64, mode)? };
        let rows = row_count.checked_mul(size_of::<Packed>() + size_of::<Draw>())
            .and_then(|n| n.checked_add(capacity.checked_mul(size_of::<Key>())?)).context("aircraft candidate vectors")?;
        let old_rows = old.rows.capacity() * size_of::<Packed>() + old.draws.capacity() * size_of::<Draw>() + old.ids.capacity() * size_of::<Key>();
        let old_gpu = old.poses.buffer_bytes() + old.poses.texture_bytes();
        Ok(AirPoseRoomBytes {
            candidate_cpu: rows.checked_add(size_of::<AirPoseRoomRequest>() + size_of::<ReadyAirPoseRoom>()).context("aircraft candidate headers")?,
            candidate_gpu: gpu, queue_gpu: queue, resident_growth: gpu.checked_sub(old_gpu).context("aircraft resident growth")?,
            recurring_growth: gpu.checked_sub(old_gpu).context("aircraft recurring growth")?,
            coordinator_growth: rows.checked_sub(old_rows).context("aircraft coordinator growth")?,
        })
    }
    pub fn request_police_air_pose_room(&self, source: &PreparedPoliceAir, capacity: usize) -> Result<AirPoseRoomRequest> {
        let quote = self.police_air_pose_room_bytes(source, capacity)?;
        let old = self.police_air.as_ref().expect("validated aircraft picture");
        let count = capacity.checked_mul(groups(source)).context("aircraft row capacity")?;
        let mut rows = Vec::with_capacity(count);
        let mut draws = Vec::with_capacity(count);
        let mut ids = Vec::with_capacity(capacity);
        ensure!(rows.capacity() == count && draws.capacity() == count && ids.capacity() == capacity, "aircraft paid vector capacities");
        rows.extend_from_slice(&old.rows); draws.extend_from_slice(&old.draws); ids.extend_from_slice(&old.ids);
        Ok(AirPoseRoomRequest {
            picture: Picture { asset: old.asset.clone(), renderer: old.renderer.clone(), generation: old.generation,
                scene: old.scene.clone(), samples: old.samples, previous: old.capacity, sequence: old.sequence,
                capacity, rows, draws, ids },
            device: self.device.clone(), queue: self.queue.clone(), loss: self.device_loss.clone(), lighting: self.lighting_owner.clone(),
            layout: old.pipelines[0].get_bind_group_layout(1), bytes: quote.candidate_gpu, mode: crate::road_pose::Mode::for_renderer(self),
        })
    }
    pub fn install_police_air_pose_room(&mut self, source: &PreparedPoliceAir, ready: ReadyAirPoseRoom) -> Result<()> {
        let old = self.police_air.as_ref().context("aircraft current publication owner")?;
        old.check(self)?;
        let p = &ready.picture;
        ensure!(source.owns(&p.asset) && source.owns(&old.asset) && Arc::ptr_eq(&p.renderer, &old.renderer)
            && Arc::ptr_eq(&p.scene, &old.scene) && p.generation == old.generation && p.samples == old.samples
            && p.previous == old.capacity && p.sequence == old.sequence && p.ids == old.ids && p.draws == old.draws
            && bytemuck::cast_slice::<Packed,u8>(&p.rows) == bytemuck::cast_slice::<Packed,u8>(&old.rows),
            "aircraft retained pose candidate changed before publication");
        let old = self.police_air.as_mut().expect("validated aircraft publication");
        let previous = old.poses.buffer_bytes() + old.poses.texture_bytes();
        let next = ready.poses.buffer_bytes() + ready.poses.texture_bytes();
        old.bytes = old.bytes.checked_sub(previous).and_then(|n| n.checked_add(next)).context("aircraft actual resident accounting")?;
        old.poses = ready.poses; old.bind = ready.bind; old.rows = ready.picture.rows;
        old.draws = ready.picture.draws; old.ids = ready.picture.ids; old.capacity = ready.picture.capacity;
        Ok(())
    }
}
