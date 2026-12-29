//! Explicit QA screenshots only. One readback holds both versions of the same
//! pre-HUD image and the exact pair of geometric inputs sent to the worker.
use super::Renderer;
use anyhow::{Context, Result, ensure};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use wgpu::*;

pub struct Capture {
    pub buffer: Buffer,
    size: [u32; 2],
    frame: AtomicU64,
    previous: AtomicU64,
}
#[derive(serde::Serialize)]
pub struct Diagnostics {
    frame: u64,
    size: [u32; 2],
    depth_range: [f32; 2],
    geometry_pixels: u64,
    moving_pixels: u64,
    max_motion_px: f32,
    rgb_mae: f64,
    previous_motion: Option<MotionSample>,
}
#[derive(serde::Serialize)]
struct MotionSample {
    frame: u64,
    moving_pixels: u64,
    max_motion_px: f32,
}
fn stride(w: u32) -> u32 {
    (4 * w).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT)
}
impl Capture {
    pub fn bytes([w, h]: [u32; 2]) -> u64 {
        u64::from(stride(w)) * u64::from(h) * 5
    }
    pub fn size(&self) -> [u32; 2] {
        self.size
    }
    pub fn rows<'a>(&self, data: &'a [u8], plane: usize) -> impl Iterator<Item = &'a [u8]> {
        let [w, h] = self.size;
        let row = stride(w) as usize;
        let image = row * h as usize;
        data[plane * image..(plane + 1) * image]
            .chunks_exact(row)
            .map(move |bytes| &bytes[..4 * w as usize])
    }
    pub(super) fn copy(&self, r: &Renderer, first: u64, images: &[&Texture]) {
        let [w, h] = self.size;
        let mut enc = r.device.create_command_encoder(&Default::default());
        for (i, t) in images.iter().enumerate() {
            enc.copy_texture_to_buffer(
                t.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &self.buffer,
                    layout: TexelCopyBufferLayout {
                        offset: (first + i as u64) * u64::from(stride(w)) * u64::from(h),
                        bytes_per_row: Some(stride(w)),
                        rows_per_image: None,
                    },
                },
                t.size(),
            );
        }
        r.queue.submit([enc.finish()]);
    }
    // Capture redraws a held frame. Keep the preceding submitted motion
    // plane as a separate sample so a moving shot can be inspected too.
    pub(super) fn previous(&self, r: &Renderer, motion: &Texture, frame: u64) {
        self.copy(r, 4, &[motion]);
        self.previous.store(frame, Ordering::Release);
    }
    pub(super) fn finish(&self, n: u64) {
        self.frame.store(n, Ordering::Release);
    }
    pub fn recorded(&self) -> bool {
        self.frame.load(Ordering::Acquire) > 0
    }
    pub fn summarize(&self, data: &[u8]) -> Result<Diagnostics> {
        ensure!(
            self.recorded() && data.len() as u64 == Self::bytes(self.size),
            "NR readback incomplete"
        );
        let mut result = Diagnostics {
            frame: self.frame.load(Ordering::Acquire),
            size: self.size,
            depth_range: [1., 0.],
            geometry_pixels: 0,
            moving_pixels: 0,
            max_motion_px: 0.,
            rgb_mae: 0.,
            previous_motion: None,
        };
        let pixels = |plane| {
            self.rows(data, plane)
                .flat_map(|row| row.as_chunks::<4>().0.iter().copied())
        };
        for bytes in pixels(1) {
            let d = f32::from_le_bytes(bytes);
            ensure!((0.0..=1.0).contains(&d), "invalid NR depth");
            result.depth_range = [result.depth_range[0].min(d), result.depth_range[1].max(d)];
            result.geometry_pixels += u64::from(d < 1.);
        }
        let measure = |plane, frame| -> Result<MotionSample> {
            let mut out = MotionSample {
                frame,
                moving_pixels: 0,
                max_motion_px: 0.,
            };
            for [a, b, c, d] in pixels(plane) {
                let f = |pair| half::f16::from_le_bytes(pair).to_f32();
                let speed = f([a, b]).hypot(f([c, d]));
                ensure!(speed.is_finite(), "invalid NR motion");
                out.max_motion_px = out.max_motion_px.max(speed);
                out.moving_pixels += u64::from(speed > 0.05);
            }
            Ok(out)
        };
        let current = measure(2, result.frame)?;
        result.max_motion_px = current.max_motion_px;
        result.moving_pixels = current.moving_pixels;
        let previous = self.previous.load(Ordering::Acquire);
        if previous > 0 {
            ensure!(previous + 1 == result.frame, "NR motion capture gap");
            result.previous_motion = Some(measure(4, previous)?);
        }
        let delta = pixels(0)
            .zip(pixels(3))
            .map(|(a, b)| (0..3).map(|k| u64::from(a[k].abs_diff(b[k]))).sum::<u64>())
            .sum::<u64>();
        result.rgb_mae = delta as f64 / (3. * f64::from(self.size[0]) * f64::from(self.size[1]));
        Ok(result)
    }
}
impl Renderer {
    pub fn capture_nr_next(&self, size: [u32; 2]) -> Result<Arc<Capture>> {
        let mut session = self
            .dlss_nr
            .as_ref()
            .context("NR disabled")?
            .lock()
            .ok()
            .context("NR session error")?;
        ensure!(
            !session.failed
                && session.surface.as_ref().is_some_and(|s| s.size == size)
                && session.frames > 0,
            "NR not ready for capture"
        );
        ensure!(
            session.capture.upgrade().is_none(),
            "NR capture already pending"
        );
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: Some("DLSS NR QA capture"),
            size: Capture::bytes(size),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let capture = Arc::new(Capture {
            buffer,
            size,
            frame: AtomicU64::new(0),
            previous: AtomicU64::new(0),
        });
        session.capture = Arc::downgrade(&capture);
        Ok(capture)
    }
}
