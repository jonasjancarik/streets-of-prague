//! One page's private cold upload. Only complete GpuModels may draw/check current.
use super::{Context, Duration, GpuImage, GpuModel, Result, ensure};
use crate::native_asphalt::image::Mips;
mod plan;
use plan::{Part, Plan, Step};
use sop_world::models::landmarks::upload_budget;
const _:()=assert!(upload_budget::ROW_ALIGNMENT==wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize
    &&upload_budget::MIP_UNIFORM_BYTES==crate::building_plaster_mips::NO_FLIP_BYTES as usize);
pub(super) struct Upload {
    plan: Plan,
    mips: Mips,
    scratch: Vec<u8>,
    submission:Option<(Step,wgpu::SubmissionIndex)>,
}
impl Upload {
    pub fn new(
        device: &wgpu::Device,
        model: &sop_world::models::landmarks::Prepared,
        image_metadata: usize,
    ) -> Result<Self> {
        let mut sizes = [[0; 2]; 8];
        for (at, image) in model.textures.iter().enumerate() {
            sizes[at] = image.size;
        }
        let plan = Plan::new(
            model.vertices.len(),
            model.triangles.len() * 12,
            &sizes[..model.textures.len()],
        )
        .context("landmark finite upload recipe")?;
        let metadata = std::mem::size_of::<GpuModel>()
            + std::mem::size_of::<Self>()
            + image_metadata
            + std::mem::size_of::<Vec<GpuModel>>()
            + 128;
        let room = super::PAGE_ALLOWANCE
            .checked_sub(metadata)
            .context("landmark private metadata allowance")?;
        let stride = model
            .textures
            .iter()
            .map(|t| t.size[0] as usize * 4)
            .max()
            .context("landmark actual images absent")?;
        let bytes = room.min(sop_world::models::landmarks::UPLOAD_SCRATCH_BYTES) / stride * stride;
        ensure!(
            bytes >= stride,
            "landmark prepaid upload batch remaining room"
        );
        let scratch = vec![0; bytes];
        ensure!(
            scratch.capacity() <= bytes,
            "landmark actual upload batch capacity"
        );
        Ok(Self {
            plan,
            submission:None,
            mips: Mips::new(device, wgpu::TextureFormat::Rgba8UnormSrgb),
            scratch,
        })
    }
    pub fn status(&self) -> (&'static str, usize, usize, usize, usize) {
        let (a, b, c, image) = self.plan.status();
        (if self.submission.is_some(){"submission_ack"}else{a}, b, c, self.plan.debited, image)
    }
    pub fn cpu_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.scratch.capacity()
    }
    pub fn uniform_bytes(&self) -> u64 {
        self.mips.uniform_bytes()
    }
}
// Vec capacity is checked by the page. These are the real pending box/header,
// ready element and transient pass/view handles inside the existing1KiB slot.
const _: () = assert!(
    std::mem::size_of::<GpuModel>()
        + std::mem::size_of::<Upload>()
        + 8 * std::mem::size_of::<GpuImage>()
        + 128
        + 4096 * 4
        <= super::PAGE_ALLOWANCE
);
pub(super) fn advance(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    gpu: &mut GpuModel,
    model: &sop_world::models::landmarks::Prepared,
    left: &mut usize,
) -> Result<bool> {
    let Some(mut pending) = gpu.upload.take() else {
        return Ok(true);
    };
    let result = (|| -> Result<bool> {
        // A timeout retains the actual submitted step and its paid Queue peak.
        // Resume its acknowledgement before issuing ANY new writes; never
        // duplicate an unacknowledged stripe or advance Source row/mip order.
        if let Some((step,index))=&pending.submission{
            finish(device,index.clone())?;
            let step=*step;pending.submission=None;
            pending.plan.commit(step);*left=left.saturating_sub(step.bytes);
        }
        while let Some(step) = pending.plan.next(*left) {
            match step.part {
                Part::Initialize => {}
                Part::Vertices { first, count } => {
                    let mut mapped = gpu
                        .vertices
                        .get_mapped_range_mut((first * 32) as u64..((first + count) * 32) as u64)
                        .context("landmark bounded vertex mapping")?;
                    for i in 0..count {
                        let v = model
                            .display_vertex(first + i)
                            .context("landmark authentic upload vertex")?;
                        mapped
                            .slice(i * 32..(i + 1) * 32)
                            .copy_from_slice(bytemuck::bytes_of(&v));
                    }
                    drop(mapped);
                    if first + count == model.vertices.len() {
                        gpu.vertices.unmap();
                    }
                }
                Part::Indices { offset, bytes } => {
                    let mut mapped = gpu
                        .indices
                        .get_mapped_range_mut(offset as u64..(offset + bytes) as u64)
                        .context("landmark bounded index mapping")?;
                    let source: &[u8] = bytemuck::cast_slice(&model.triangles);
                    mapped
                        .slice(..)
                        .copy_from_slice(&source[offset..offset + bytes]);
                    drop(mapped);
                    if offset + bytes == source.len() {
                        gpu.indices.unmap();
                    }
                }
                Part::Rgb { image, row, rows } => {
                    ensure!(upload_budget::row_stride(model.textures[image].size[0]).context("landmark aligned row width")?*rows as usize<=upload_budget::QUEUE_BYTES,"landmark actual stripe exceeds prepaid Queue peak");
                    crate::native_asphalt::image::upload_rgb_rows(
                        queue,
                        &gpu.images[image].texture,
                        model.textures[image]
                            .rgb8
                            .as_ref()
                            .context("landmark retained RGB8 absent")?,
                        model.textures[image].size,
                        row,
                        rows,
                        &mut pending.scratch,
                    )?;
                    let index=queue.submit([]);
                    pending.submission=Some((step,index.clone()));
                    finish(device,index)?;
                    pending.submission=None;
                }
                Part::Mip {
                    image,
                    level,
                    row,
                    rows,
                } => {
                    let mut encoder =
                        device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("bounded Source landmark mip rows"),
                        });
                    pending.mips.encode(
                        device,
                        &mut encoder,
                        &gpu.images[image].texture,
                        level,
                        row..row + rows,
                        pending.plan.dimensions(level),
                    );
                    let index=queue.submit([encoder.finish()]);
                    pending.submission=Some((step,index.clone()));
                    finish(device,index)?;
                    pending.submission=None;
                }
            }
            pending.plan.commit(step);
            *left -= step.bytes;
        }
        if pending.plan.complete() {
            ensure!(
                pending.plan.debited == model.upload_bytes(),
                "landmark exact whole GPU upload invoice"
            );
            Ok(true)
        } else {
            Ok(false)
        }
    })();
    if !matches!(result, Ok(true)) {
        gpu.upload = Some(pending);
    }
    result
}
fn finish(device: &wgpu::Device, index: wgpu::SubmissionIndex) -> Result<()> {
    // No escaping Queue staging when a later frame cancels this page. This is
    // cold work only; no simulation tick/clock or geometry owner is advanced.
    device.poll(wgpu::PollType::Wait {
        submission_index: Some(index),
        timeout: Some(Duration::from_secs(30)),
    })?;
    Ok(())
}
