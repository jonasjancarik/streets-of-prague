//! parkPerennials.ts. Local plants use the same canopy vertex layout as
//! the winter garlands and share their atlas, camera and atmospheric lighting.
use super::{Instance, Ready, Renderer, Result, Usage, ensure};
use sop_world::tree_instances::Plant;
pub(super) const CAP: usize = 65536;
const PARTS: [[u32; 2]; 4] = [[0, 600], [600, 198], [798, 600], [1398, 1098]];
const DATA: &[u8; 109824] = include_bytes!("../../../assets/park-perennials-v1.bin");
pub const CPU: usize = CAP * (160 + 2 * 12) + DATA.len() + 4096;
pub const GPU: usize = CAP * 80 + DATA.len();

fn beds(day: f64) -> [bool; 4] {
    let ramp = |a: f64, b: f64| {
        let t = ((day - a) / (b - a)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let active = ramp(95., 112.) * (1. - ramp(290., 305.)) > 0.12;
    let bloom = active
        && (ramp(100., 112.) * (1. - ramp(135., 150.)))
            .max(ramp(150., 170.) * (1. - ramp(270., 292.)))
            > 0.25;
    [active, bloom, active, bloom && day >= 145.]
}

pub(super) struct Beds {
    mesh: wgpu::Buffer,
    active: Vec<[u32; 3]>,
    next: Vec<[u32; 3]>,
    rows: Vec<Instance>,
    staged: Vec<Instance>,
    ends: [u32; 4],
    dirty: bool,
}
impl Beds {
    pub fn new(device: &wgpu::Device) -> Result<Self> {
        let mesh =
            crate::buffer_upload::create(device, "park flowers and leaves", DATA, Usage::VERTEX)?;
        let mut b = Self {
            mesh,
            active: Vec::new(),
            next: Vec::new(),
            rows: Vec::new(),
            staged: Vec::new(),
            ends: [0; 4],
            dirty: false,
        };
        b.rows.try_reserve_exact(CAP)?;
        b.staged.try_reserve_exact(CAP)?;
        b.active.try_reserve_exact(CAP)?;
        b.next.try_reserve_exact(CAP)?;
        Ok(b)
    }
    pub fn flush(&mut self, q: &wgpu::Queue, buffer: &wgpu::Buffer) -> (u64, u64) {
        if !std::mem::take(&mut self.dirty) || self.rows.is_empty() {
            return (0, 0);
        }
        let data = bytemuck::cast_slice(&self.rows);
        q.write_buffer(buffer, super::POSES as u64 * 80, data);
        (data.len() as u64, 1)
    }
}

impl Renderer {
    pub fn stage_park_beds<'a, I: Iterator<Item = &'a Plant>>(
        &self,
        day: f64,
        eye: [f64; 3],
        plants: impl Fn(f64) -> I,
    ) -> Result<()> {
        let Some(bank) = self.umbrellas.as_ref().and_then(|u| u.festive.as_ref()) else {
            return Ok(());
        };
        let mut upload = bank.upload.lock().unwrap();
        let b = &mut upload.beds;
        b.next.clear();
        b.staged.clear();
        const REACH: f64 = 64.;
        let mut ends = [0; 4];
        for (i, show) in beds(day).into_iter().enumerate() {
            if show {
                for p in plants(REACH) {
                    let [x, y, north, turn, scale, kind, east, slope] = p.pose;
                    if kind as usize != i / 2 {
                        continue;
                    }
                    let id = p.origin.map(f32::to_bits);
                    let d = glam::DVec3::from_array(eye)
                        .distance(glam::Vec3::from_array(p.origin).as_dvec3());
                    if d >= REACH
                        || (d >= 57.6
                            && !b.active.is_empty()
                            && b.active.binary_search(&id).is_err())
                    {
                        continue;
                    }
                    ensure!(b.staged.len() < CAP, "Source visible park beds");
                    if i % 2 == 0 {
                        b.next.push(id);
                    }
                    let normal = glam::Vec3::new(-east, 1., slope).normalize();
                    let q = glam::Quat::from_rotation_arc(glam::Vec3::Y, normal)
                        * glam::Quat::from_rotation_y(turn);
                    let matrix = glam::Mat4::from_scale_rotation_translation(
                        glam::Vec3::splat(scale),
                        q,
                        glam::Vec3::new(x, y, -north),
                    );
                    b.staged.push(Instance {
                        matrix: matrix.to_cols_array_2d(),
                        colour: [7. + (i % 2) as f32, 0., 0., 1.],
                    });
                }
            }
            ends[i] = b.staged.len() as u32;
        }
        b.next.sort_unstable();
        b.next.dedup();
        std::mem::swap(&mut b.active, &mut b.next);
        b.ends = ends;
        if b.staged != b.rows {
            std::mem::swap(&mut b.rows, &mut b.staged);
            b.dirty = true;
        }
        Ok(())
    }
}
impl Ready {
    pub(super) fn draw_park_beds(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        let Some(bank) = &self.festive else { return };
        let u = bank.upload.lock().unwrap();
        let b = &u.beds;
        if b.dirty || b.rows.is_empty() {
            return;
        }
        pass.set_pipeline(&bank.plants);
        pass.set_bind_group(1, &bank.poses, &[]);
        pass.set_bind_group(2, &bank.materials[0], &[]);
        pass.set_vertex_buffer(0, b.mesh.slice(..));
        if self.vertex_instances {
            pass.set_vertex_buffer(1, bank.buffer.slice(..));
        }
        let base = super::POSES as u32;
        let mut start = 0;
        for ([first, n], end) in PARTS.into_iter().zip(b.ends) {
            if end > start {
                pass.draw(first..first + n, base + start..base + end);
                stats.actor_draws += 1;
                stats.triangles += u64::from(n / 3) * u64::from(end - start);
            }
            start = end;
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn planted_and_bloom_seasons() {
        assert_eq!(super::beds(30.), [false; 4]);
        assert_eq!(super::beds(120.), [true, true, true, false]);
        assert_eq!(super::beds(150.), [true, false, true, false]);
        assert_eq!(super::beds(200.), [true; 4]);
    }
}
