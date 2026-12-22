//! Fourteen immutable authentic donors over one accepted 48-record pose bank.
//! The caller pays complete current/candidate/initial-upload ownership first.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub const DONORS: usize = 14;
pub const CIVILIAN_ROOM: usize = 48;

#[derive(Clone, Copy)]
pub struct DonorInstance<'a> {
    pub donor: u8,
    pub id: CityActorId,
    pub packet: &'a AvatarDrawPacket,
}

/// Conservative complete preparation quote: one real donor at a time has a
/// temporary one-record coordinator/bank before joining the shared bank. No
/// resource may be refunded until its actual upload has acknowledged.
pub fn donor_cpu_bytes(sources: &[Arc<PreparedAvatar>; DONORS]) -> Result<usize> {
    let mut bytes = role_cpu_capacity_bytes(&sources[9], CIVILIAN_ROOM)?;
    for (i, source) in sources.iter().enumerate() {
        ensure!(
            source.source.choice.index() == i,
            "actual donor catalogue order"
        );
        if i != 9 {
            bytes += role_cpu_capacity_bytes(source, 1)?;
        }
    }
    Ok(bytes + size_of::<ReadyCityAvatars>() + size_of::<Frame>())
}

fn donor_gpu_bytes(
    sources: &[Arc<PreparedAvatar>; DONORS],
    limits: &wgpu::Limits,
    mode: crate::road_pose::Mode,
) -> Result<super::super::AvatarGpuBytes> {
    let mut result = super::super::AvatarGpuBytes {
        buffers: 0,
        textures: 0,
    };
    for (i, source) in sources.iter().enumerate() {
        ensure!(
            source.source.choice.index() == i,
            "actual donor catalogue order"
        );
        let b = super::super::validate_source(source, limits)?;
        // All immutable geometry, material uniforms and textures survive. Only
        // the transient single uniform is replaced by the one shared bank.
        result.buffers = result
            .buffers
            .checked_add(b.buffers - 5376)
            .context("donor buffer quote overflow")?;
        result.textures = result
            .textures
            .checked_add(b.textures)
            .context("donor texture quote overflow")?;
    }
    let pose = (CIVILIAN_ROOM * PACKED_POSE_BYTES) as u64;
    if mode == crate::road_pose::Mode::Storage {
        result.buffers += pose;
    } else {
        result.textures += crate::road_pose::avatar::bytes(CIVILIAN_ROOM) as u64;
    }
    Ok(result)
}

impl Renderer {
    pub fn civilian_donor_cpu_bytes(source: &PreparedAvatar) -> Result<usize> {
        role_cpu_capacity_bytes(source, 1)
    }
    pub fn source_civilian_donor_ready_for(&self, source: &AvatarSource) -> bool {
        self.city_avatars.as_ref().is_some_and(|root| {
            root.check(self).is_ok()
                && (root.owns(source) || root.donors.iter().any(|donor| donor.owns(source)))
        })
    }
    pub async fn prepare_source_civilian_donor(
        &self,
        source: &PreparedAvatar,
    ) -> Result<ReadyCityAvatars> {
        ensure!(
            source.source.choice.index() != 9,
            "M013 retains its actual accepted bank"
        );
        let root = self
            .city_avatars
            .as_ref()
            .context("same accepted civilian pose bank")?;
        root.check(self)?;
        ensure!(
            root.frame.status.capacity == CIVILIAN_ROOM,
            "same global48 pose capacity"
        );
        // Once the immutable pool has uploaded and acknowledged the actual
        // model, only its material uniforms differ. Use this device's root
        // pipelines, pose and bindings directly. Building a transient SELF
        // and a one-instance pose bank also compiled the same shaders again
        // for every additional civilian during play.
        if let Some(pool) = &self.avatar_immutable
            && pool.complete(source)
        {
            pool.check(self)?;
            self.device_loss.poll_and_check(&self.device, &self.lighting_owner)?;
            super::super::validate_source(source, &self.device.limits())?;
            let (body, phone, textures) = pool.assets(source)?;
            let frame = Frame::new(1)?;
            let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let (materials, sampler) = self.avatar_materials(
                source, &textures, &root.legacy[0].get_bind_group_layout(2),
            );
            let validation = validation.pop();
            let oom = oom.pop();
            let validation = validation.await;
            let oom = oom.await;
            if let Some(error) = validation.or(oom) {
                anyhow::bail!("civilian donor material preparation: {error}");
            }
            self.device_loss.poll_and_check(&self.device, &self.lighting_owner)?;
            let mut donor = ReadyCityAvatars {
                owner: source.source.identity(),
                renderer: self.hatch_owner.clone(),
                scene: self.source_scene.as_ref().map(SceneOwner::new),
                body, phone, materials,
                _textures: textures,
                _sampler: sampler,
                texture_bytes: 0,
                pose: root.pose.clone(),
                pose_credit: root.pose_credit.clone(),
                bind: root.bind.clone(),
                legacy: root.legacy.clone(),
                source: root.source.clone(),
                frame,
                first_instance: 0,
                draw_instances: Some(0),
                draw_phones: None,
                pose_dirty: std::sync::atomic::AtomicBool::new(false),
                donors: Vec::new(),
                borrowed_pose: true,
                coarse: None,
                preparation_pose_overlap_bytes: 0,
            };
            donor.frame.packed = Vec::new();
            donor.frame.ids = Vec::new();
            donor.frame.identity_scratch = Vec::new();
            donor.check(self)?;
            return Ok(donor);
        }
        let mut donor = self
            .prepare_role_avatars_mode_inner(
                source,
                1,
                crate::road_pose::Mode::for_renderer(self),
                false,
            )
            .await?;
        donor.pose = Arc::clone(&root.pose);
        donor.pose_credit = root.pose_credit.clone();
        donor.bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("same global48 donor pose bank"),
            layout: &donor.legacy[0].get_bind_group_layout(1),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: donor.pose.binding(),
            }],
        });
        donor.borrowed_pose = true;
        donor.draw_instances = Some(0);
        donor.frame.packed = Vec::new();
        donor.frame.ids = Vec::new();
        donor.frame.identity_scratch = Vec::new();
        Ok(donor)
    }
    pub fn install_source_civilian_donor(
        &mut self,
        source: &AvatarSource,
        donor: ReadyCityAvatars,
    ) -> Result<()> {
        donor.check(self)?;
        ensure!(
            donor.owns(source) && donor.borrowed_pose && donor.draw_instances == Some(0),
            "same acknowledged inactive donor"
        );
        let root = self
            .city_avatars
            .as_ref()
            .context("actual accepted global bank")?;
        root.check(self)?;
        ensure!(
            Arc::ptr_eq(&root.pose, &donor.pose)
                && root.donors.len() < DONORS - 1
                && root.donors.iter().all(|other| !other.owns(source)),
            "actual immutable donor extension ownership"
        );
        let root = self
            .city_avatars
            .as_mut()
            .expect("validated donor extension");
        ensure!(
            root.donors.capacity() >= DONORS - 1,
            "prepaid donor sibling headers"
        );
        root.donors.push(donor);
        Ok(())
    }
    /// Reserve these typed headers from the SAME Cache before this call.
    pub fn prepare_source_civilian_donor_headers(&mut self) -> Result<usize> {
        let root = self
            .city_avatars
            .as_mut()
            .context("actual accepted global bank")?;
        if root.donors.capacity() < DONORS - 1 {
            root.donors
                .try_reserve_exact(DONORS - 1 - root.donors.len())?;
        }
        ensure!(
            root.donors.capacity() == DONORS - 1,
            "actual donor sibling header capacity"
        );
        Ok((DONORS - 1) * size_of::<ReadyCityAvatars>())
    }
    pub async fn prepare_source_civilian_donors(
        &self,
        sources: &[Arc<PreparedAvatar>; DONORS],
    ) -> Result<ReadyCityAvatars> {
        donor_cpu_bytes(sources)?;
        let mode = crate::road_pose::Mode::for_renderer(self);
        donor_gpu_bytes(sources, &self.device.limits(), mode)?;
        let mut root = self
            .prepare_role_avatars_mode_inner(&sources[9], CIVILIAN_ROOM, mode, false)
            .await?;
        root.donors.try_reserve_exact(DONORS - 1)?;
        ensure!(
            root.donors.capacity() == DONORS - 1,
            "paid donor owner headers"
        );
        for (i, source) in sources.iter().enumerate() {
            if i == 9 {
                continue;
            }
            let mut donor = self
                .prepare_role_avatars_mode_inner(source, 1, mode, false)
                .await?;
            // The helper has already waited for the actual initial submission.
            // Its temporary pose is dropped before its preparation loan ends.
            donor.pose = Arc::clone(&root.pose);
            donor.pose_credit = root.pose_credit.clone();
            donor.bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("same global civilian pose bank, authentic donor"),
                layout: &donor.legacy[0].get_bind_group_layout(1),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: donor.pose.binding(),
                }],
            });
            donor.borrowed_pose = true;
            donor.draw_instances = Some(0);
            donor.frame.packed = Vec::new();
            donor.frame.ids = Vec::new();
            donor.frame.identity_scratch = Vec::new();
            root.donors.push(donor);
        }
        root.draw_instances = Some(0);
        root.check(self)?;
        Ok(root)
    }

    pub fn update_source_civilian_donors(
        &mut self,
        sources: &[Arc<PreparedAvatar>; DONORS],
        input: &[DonorInstance<'_>],
    ) -> Result<()> {
        ensure!(
            input.len() <= CIVILIAN_ROOM,
            "same complete Source avatar claim bound"
        );
        let root = self
            .city_avatars
            .as_ref()
            .context("actual donor bank absent")?;
        root.check(self)?;
        ensure!(
            root.donors.len() == DONORS - 1 && root.owns(&sources[9].source),
            "actual complete donor bank owner"
        );
        let mut choices = [0u8; DONORS - 1];
        for (choice, donor) in choices.iter_mut().zip(&root.donors) {
            *choice = donor_choice(donor, sources)?;
        }
        // Every owner/count refusal precedes mutation of accepted CPU/GPU data.
        let staged = self.has_source_people_queue();
        let root = self.city_avatars.as_mut().expect("validated donor bank");
        let ranges = root.frame.prepare_donors(input, |donor| {
            sources.get(usize::from(donor)).map(|source| &source.source)
        })?;
        let DonorRanges {
            counts,
            starts,
            phones,
            changed,
        } = ranges;
        root.first_instance = starts[9];
        root.draw_instances = Some(counts[9]);
        root.draw_phones = Some(phones[9]);
        for (donor, choice) in root.donors.iter_mut().zip(choices) {
            let choice = usize::from(choice);
            donor.first_instance = starts[choice];
            donor.draw_instances = Some(counts[choice]);
            donor.frame.status.visible = counts[choice] as usize;
            donor.frame.status.phones = phones[choice];
        }
        if !needs_upload(&root.pose_dirty, staged, changed) {
            return Ok(());
        }
        if staged {
            self.mark_source_people_dirty();
            return Ok(());
        }
        if !root.frame.packed.is_empty() {
            let bytes = bytemuck::cast_slice(&root.frame.packed);
            let writes = root.pose.write(&self.queue, bytes);
            if self.profiling {
                let mut uploads = self.uploads.lock().unwrap();
                uploads.0 += bytes.len() as u64;
                uploads.1 += writes;
            }
        }
        Ok(())
    }
}

// A redraw or capture may replace a staged picture before its submission.
// Equal CPU rows only mean the GPU is current once that write has flushed.
fn needs_upload(pending: &AtomicBool, staged: bool, changed: bool) -> bool {
    if staged {
        if changed {
            pending.store(true, Ordering::Release);
        }
        pending.load(Ordering::Acquire)
    } else {
        pending.swap(false, Ordering::AcqRel) || changed
    }
}

fn donor_choice(donor: &ReadyCityAvatars, sources: &[Arc<PreparedAvatar>; DONORS]) -> Result<u8> {
    sources
        .iter()
        .position(|source| donor.owns(&source.source))
        .map(|i| i as u8)
        .context("donor source identity absent")
}

struct DonorRanges {
    counts: [u32; DONORS],
    starts: [u32; DONORS],
    phones: [usize; DONORS],
    changed: bool,
}
pub const DONOR_UPDATE_CPU_BYTES: usize =
    size_of::<DonorRanges>() + size_of::<[DonorInstance<'static>; CIVILIAN_ROOM]>()
        + size_of::<[u8; DONORS - 1]>();
impl Frame {
    fn prepare_donors<'a>(
        &mut self,
        input: &[DonorInstance<'_>],
        source: impl Fn(u8) -> Option<&'a AvatarSource>,
    ) -> Result<DonorRanges> {
        ensure!(
            input.len() <= CIVILIAN_ROOM && self.status.capacity == CIVILIAN_ROOM,
            "same funded complete civilian frame"
        );
        let mut ranges = DonorRanges {
            counts: [0; DONORS],
            starts: [0; DONORS],
            phones: [0; DONORS],
            changed: input.len() > self.packed.len(),
        };
        for (at, row) in input.iter().enumerate() {
            let donor = usize::from(row.donor);
            ensure!(
                donor < DONORS && source(row.donor).is_some_and(|source| row.packet.owns(source)),
                "same donor full packet owner"
            );
            ensure!(
                input[..at]
                    .iter()
                    .all(|other| other.id.encoded() as u32 != row.id.encoded() as u32),
                "duplicate complete civilian identity"
            );
            ranges.counts[donor] += 1;
            ranges.phones[donor] += usize::from(row.packet.phone_visible());
        }
        // Stable input order is retained within each actual mesh's contiguous
        // range. All three Vecs were prepaid once at48; no recurring allocation.
        self.ids.clear();
        self.packed.truncate(input.len());
        self.simple = (0, 0);
        self.status = Status { capacity: CIVILIAN_ROOM, ..Default::default() };
        let mut offset = 0;
        for donor in 0..DONORS {
            ranges.starts[donor] = offset;
            for row in input.iter().filter(|row| usize::from(row.donor) == donor) {
                let i = self.ids.len();
                self.ids.push(row.id.encoded());
                let control = [u32::from(row.packet.phone_visible()), 0, 0, 0];
                // Compare exact active bytes including bones, outfit, model and
                // phone mask. Identities and draw ranges still update when a
                // replacement happens to use an identical GPU pose.
                if let Some(old) = self.packed.get_mut(i) {
                    if !ranges.changed && old.control == control
                        && bytemuck::bytes_of(&old.pose) == bytemuck::bytes_of(row.packet.uniform()) {
                        continue;
                    }
                    ranges.changed = true;
                    old.control = control;
                    old.pose = *row.packet.uniform();
                } else {
                    self.packed.push(Packed { pose: *row.packet.uniform(), control });
                }
            }
            offset += ranges.counts[donor];
        }
        self.status.visible = input.len();
        self.status.phones = ranges.phones.iter().sum();
        for (dst, id) in self.status.ids.iter_mut().zip(&self.ids) {
            *dst = *id;
        }
        Ok(ranges)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unchanged_donor_redraw_preserves_pending_write_until_flush() {
        let pending = AtomicBool::new(false);
        assert!(!needs_upload(&pending, true, false));
        assert!(needs_upload(&pending, true, true));
        assert!(needs_upload(&pending, true, false));
        assert!(pending.swap(false, Ordering::AcqRel));
        assert!(!needs_upload(&pending, true, false));
        assert!(needs_upload(&pending, true, true));
        // A direct picture following a staged one owns the outstanding write.
        assert!(needs_upload(&pending, false, false));
        assert!(!needs_upload(&pending, false, false));
        assert!(needs_upload(&pending, false, true));
    }
    #[test]
    fn actual_two_donors_share_one_paid_frame_stable_ranges_and_refuse_atomically() {
        use sop_world::models::avatar::{AvatarAppearance, AvatarChoice};
        let root =
            std::env::var_os("SOP_TEST_ASSETS").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public")).join("rocketbox");
        let read = |name: &str| std::fs::read(root.join(name)).unwrap();
        let motion = read("clips.bin");
        let actions = read("actions.bin");
        let source = |choice: u8| {
            let choice = AvatarChoice::new(choice).unwrap();
            PreparedAvatar::prepare(
                choice,
                &read(&format!("{}.glb", choice.id())),
                &motion,
                &actions,
                AvatarAppearance {
                    look: None,
                    outfit: -1,
                },
            )
            .unwrap()
        };
        let a = source(0);
        let b = source(9);
        let pa = a.pose(&a.civilian_controller(1, 0).unwrap()).unwrap();
        let pb = b.pose(&b.civilian_controller(1, 0).unwrap()).unwrap();
        let lookup = |choice: u8| match choice {
            0 => Some(&a.source),
            9 => Some(&b.source),
            _ => None,
        };
        let ids = sop_core::city_identity::CityIds::new(
            &sop_core::network::GraphBudget::new(Default::default()),
            3,
        )
        .unwrap();
        let leases: [_; 3] = std::array::from_fn(|_| ids.allocate().unwrap());
        let input = [
            DonorInstance {
                donor: 9,
                id: leases[0].id(),
                packet: &pb,
            },
            DonorInstance {
                donor: 0,
                id: leases[1].id(),
                packet: &pa,
            },
            DonorInstance {
                donor: 9,
                id: leases[2].id(),
                packet: &pb,
            },
        ];
        let mut frame = Frame::role(CIVILIAN_ROOM).unwrap();
        let capacities = (
            frame.packed.capacity(),
            frame.ids.capacity(),
            frame.identity_scratch.capacity(),
        );
        let ranges = frame.prepare_donors(&input, lookup).unwrap();
        assert!(ranges.changed);
        assert_eq!(
            (
                ranges.starts[0],
                ranges.counts[0],
                ranges.starts[9],
                ranges.counts[9]
            ),
            (0, 1, 1, 2)
        );
        assert_eq!(
            frame.ids,
            [
                leases[1].id().encoded(),
                leases[0].id().encoded(),
                leases[2].id().encoded()
            ]
        );
        let accepted = frame.ids.clone();
        let packed = bytemuck::cast_slice::<Packed, u8>(&frame.packed).to_vec();
        let duplicate = [
            input[0],
            DonorInstance {
                id: input[0].id,
                ..input[1]
            },
        ];
        assert!(frame.prepare_donors(&duplicate, lookup).is_err());
        assert!(
            frame
                .prepare_donors(
                    &[DonorInstance {
                        donor: 0,
                        ..input[0]
                    }],
                    lookup
                )
                .is_err()
        );
        assert!(frame.prepare_donors(&input, |_| None).is_err());
        assert_eq!(frame.ids, accepted);
        assert_eq!(bytemuck::cast_slice::<Packed, u8>(&frame.packed), packed);
        for _ in 0..8 {
            assert!(!frame.prepare_donors(&input, lookup).unwrap().changed);
        }
        let swapped = [input[2], input[1], input[0]];
        assert!(!frame.prepare_donors(&swapped, lookup).unwrap().changed);
        assert_eq!(frame.ids[1], input[2].id.encoded());
        let different = AvatarDrawPacket::new(
            &b.source, b.civilian_controller(1, 0).unwrap().evaluator(),
            glam::DMat4::from_translation(glam::DVec3::X),
            b.dye, &b.phone, true,
        ).unwrap();
        let moved = [input[0], input[1], DonorInstance { packet: &different, ..input[2] }];
        assert!(frame.prepare_donors(&moved, lookup).unwrap().changed);
        assert!(!frame.prepare_donors(&moved[..2], lookup).unwrap().changed);
        assert_eq!(frame.status.visible, 2);
        assert!(frame.prepare_donors(&moved, lookup).unwrap().changed);
        assert!(!frame.prepare_donors(&[], lookup).unwrap().changed);
        assert_eq!(frame.status.visible, 0);
        assert!(frame.prepare_donors(&input, lookup).unwrap().changed);
        assert_eq!(
            capacities,
            (
                frame.packed.capacity(),
                frame.ids.capacity(),
                frame.identity_scratch.capacity()
            )
        );
        assert!(
            DONOR_UPDATE_CPU_BYTES
                >= size_of::<DonorRanges>() + CIVILIAN_ROOM * size_of::<DonorInstance<'_>>()
        );
    }
}
