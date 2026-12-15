//! Linear same-key image slot publication over the existing StopSign family.
use super::*;
use sop_world::models::stop_bank::{Bank, Decoded, GPU_UPLOAD_CREDIT, PRINT_SLOTS};
use sop_world::models::stop_signs::TextureRole;
impl Renderer {
    pub fn stop_upload_available(&self) -> bool {
        self.stop_signs
            .as_ref()
            .and_then(|b| b.slots.as_ref())
            .is_some_and(|s| !s.upload.load(std::sync::atomic::Ordering::Acquire))
    }
    pub fn stop_bank_ready(&self, source: &Bank) -> bool {
        self.stop_signs
            .as_ref()
            .is_some_and(|b| b.check(self).is_ok() && b.source.residency() && source.owns(&b.owner))
    }
    pub fn stop_image_ready(&self, source: &Bank, key: u32, slot: Slot) -> bool {
        self.stop_bank_ready(source)
            && self
                .stop_signs
                .as_ref()
                .and_then(|b| b.slots.as_ref())
                .is_some_and(|s| match slot {
                    Slot::Label(n) => s.labels.get(n) == Some(&Some(key)),
                    Slot::Print(n) => s.prints.get(n) == Some(&Some(key)),
                })
    }
    pub fn upload_stop_image(
        &mut self,
        source: &Bank,
        key: u32,
        slot: Slot,
        image: &Decoded,
    ) -> Result<()> {
        ensure!(
            self.stop_bank_ready(source) && source.owns_decoded(image),
            "actual stop image/GPU source owner"
        );
        let sign = source
            .signs
            .get(key as usize)
            .filter(|s| s.key == key)
            .context("actual stop sign key")?;
        let (group, layer, old) = {
            let b = self.stop_signs.as_ref().unwrap();
            let slots = b.slots.as_ref().unwrap();
            match slot {
                Slot::Label(n) => {
                    ensure!(
                        n < b.source.visible_capacity()
                            && image.id == sign.label
                            && image.texture.role == TextureRole::Label,
                        "actual stop label association"
                    );
                    ensure!(
                        slots.labels[n] == Some(key)
                            || !b.frame.data.poses[..b.frame.status.visible]
                                .iter()
                                .any(|p| p.label == n as u32),
                        "stop label slot still used by previous published owner"
                    );
                    (1, n as u32, slots.labels[n])
                }
                Slot::Print(n) => {
                    ensure!(
                        n < PRINT_SLOTS
                            && image.id == sign.print
                            && image.texture.role == TextureRole::Print,
                        "actual stop print association"
                    );
                    ensure!(
                        slots.prints[n] == Some(key)
                            || !b.frame.data.poses[..b.frame.status.visible]
                                .iter()
                                .any(|p| p.printed == n as u32 + 1),
                        "stop print slot still used by previous published owner"
                    );
                    (0, n as u32 + 1, slots.prints[n])
                }
            }
        };
        let _ = old;
        ensure!(
            self.stop_upload_available() && image.texture.rgba.len() as u64 <= GPU_UPLOAD_CREDIT,
            "stop image fixed single GPU staging credit"
        );
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("bounded Source stop image mip upload"),
            });
        self.stop_signs.as_ref().unwrap().textures.upload(
            self,
            group,
            layer,
            &image.texture,
            &mut encoder,
        )?;
        self.queue.submit([encoder.finish()]);
        let upload = self
            .stop_signs
            .as_ref()
            .unwrap()
            .slots
            .as_ref()
            .unwrap()
            .upload
            .clone();
        upload.store(true, std::sync::atomic::Ordering::Release);
        self.queue.on_submitted_work_done(move || {
            upload.store(false, std::sync::atomic::Ordering::Release)
        });
        let slots = self.stop_signs.as_mut().unwrap().slots.as_mut().unwrap();
        match slot {
            Slot::Label(n) => slots.labels[n] = Some(key),
            Slot::Print(n) => slots.prints[n] = Some(key),
        }
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Source family, visible bindings and same camera/view inputs"
    )]
    pub fn update_stop_bank(
        &mut self,
        source: &Bank,
        bindings: &[Binding],
        camera: Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        instances: &[Instance],
        centre: [f64;2],
    ) -> Result<()> {
        ensure!(
            self.stop_bank_ready(source) && bindings.len() <= MAX_VISIBLE,
            "stop bank actual GPU/binding capacity"
        );
        for (n, b) in bindings.iter().enumerate() {
            ensure!(
                bindings[..n]
                    .iter()
                    .all(|p| p.key != b.key && p.label != b.label)
                    && self.stop_image_ready(source, b.key, Slot::Label(b.label))
                    && b.printed.is_none_or(|s| self.stop_image_ready(
                        source,
                        b.key,
                        Slot::Print(s)
                    )),
                "actual stop binding/slot owner"
            );
        }
        let template = {
            let b = self.stop_signs.as_mut().unwrap();
            b.keys.clear();
            let buses = source.bus_count();
            b.keys.extend(bindings.iter().map(|b| Key {
                tram: b.key as usize >= buses,
                key: b.key,
                label: b.label as u32,
                printed: b.printed.map_or(0, |p| p as u32 + 1),
            }));
            b.source.clone()
        };
        self.update_stop_signs_at(&template, camera, aspect, street, wear, instances, centre)
    }
    pub fn stop_residency_status(&self) -> Option<ResidencyStatus> {
        self.stop_signs
            .as_ref()
            .filter(|b| b.slots.is_some())
            .map(|b| ResidencyStatus {
                label_capacity: b.source.visible_capacity(),
                print_capacity: PRINT_SLOTS,
                visible_capacity: b.source.visible_capacity(),
                visible: b.frame.status.visible,
                printed: b.frame.status.printed,
                labels: b.slots.as_ref().unwrap().labels[..b.source.visible_capacity()].to_vec(),
                prints: b.slots.as_ref().unwrap().prints,
                buffers: b.plan.retained_buffers,
                textures: b.textures.bytes,
                upload_credit: GPU_UPLOAD_CREDIT,
                total_reserved_gpu_bytes: b.plan.retained_buffers
                    + b.textures.bytes
                    + GPU_UPLOAD_CREDIT,
            })
    }
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct ResidencyStatus {
    pub label_capacity: usize,
    pub print_capacity: usize,
    pub visible_capacity: usize,
    pub visible: usize,
    pub printed: usize,
    pub labels: Vec<Option<u32>>,
    pub prints: [Option<u32>; PRINT_SLOTS],
    pub buffers: u64,
    pub textures: u64,
    pub upload_credit: u64,
    pub total_reserved_gpu_bytes: u64,
}
