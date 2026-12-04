//! One page's private cold upload. Only complete GpuModels may draw/check current.
use super::{Context, Duration, GpuModel, Result, ensure};
use crate::native_asphalt::image::Mips;
mod plan;
use plan::{Part, Plan};
pub(super) struct Upload {
    plan: Plan,
    mips: Mips,
    scratch: Vec<u8>,
}
impl Upload {
    pub fn new(
        device: &wgpu::Device,
        model: &sop_world::models::landmarks::Prepared,
    ) -> Result<Self> {
        let plan = Plan::new(
            model.vertices.len(),
            model.triangles.len() * 12,
            model.texture.size,
        )
        .context("landmark finite upload recipe")?;
        let scratch = vec![
            0;
            sop_world::models::landmarks::UPLOAD_SCRATCH_BYTES
                .min(model.texture.rgba_bytes())
        ];
        let out = Self {
            plan,
            mips: Mips::new(device, wgpu::TextureFormat::Rgba8UnormSrgb),
            scratch,
        };
        ensure!(
            out.scratch.capacity() <= sop_world::models::landmarks::UPLOAD_SCRATCH_BYTES,
            "landmark actual upload scratch capacity"
        );
        Ok(out)
    }
    pub fn status(&self) -> (&'static str, usize, usize, usize) {
        let (a, b, c) = self.plan.status();
        (a, b, c, self.plan.debited)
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
const _: () =
    assert!(std::mem::size_of::<GpuModel>() + std::mem::size_of::<Upload>() + 128 <= 1024);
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
                Part::Rgb { row, rows } => {
                    crate::native_asphalt::image::upload_rgb_rows(
                        queue,
                        &gpu._texture,
                        model
                            .texture
                            .rgb8
                            .as_ref()
                            .context("landmark retained RGB8 absent")?,
                        model.texture.size,
                        row,
                        rows,
                        &mut pending.scratch,
                    )?;
                    finish(device, queue.submit([]))?;
                }
                Part::Mip { level, row, rows } => {
                    let mut encoder =
                        device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("bounded Source landmark mip rows"),
                        });
                    pending.mips.encode(
                        device,
                        &mut encoder,
                        &gpu._texture,
                        level,
                        row..row + rows,
                        pending.plan.dimensions(level),
                    );
                    finish(device, queue.submit([encoder.finish()]))?;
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
