//! Source flat furniture. Both families share the existing atlas, pipelines,
//! ticket pins and the same camera transaction as the mapped bins. The tail
//! of the matrix buffer is disjoint from bin and bench writes.
use super::*;
use sop_world::furniture_placement::Kind;
use wgpu::util::DeviceExt;

const SOURCE: &[u8; 60144] = include_bytes!("../../../../assets/furniture-paving-v1.bin");
const STREET: usize = (72 + 1236) * 44;
pub(super) const CAPACITY: usize = 4096;
pub(super) const POSE_BYTES: u64 = ((MAX_INSTANCES + CAPACITY) * 64) as u64;
pub(super) const GPU_BYTES: u64 = SOURCE.len() as u64;
const COUNTS: [[u32; 2]; 2] = [[72, 1236], [36, 36]];
pub(super) fn upload(device: &wgpu::Device) -> [wgpu::Buffer; 2] {
    [&SOURCE[..STREET], &SOURCE[STREET..]].map(|contents| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Source Stolpersteine and tree grates"),
            contents,
            usage: wgpu::BufferUsages::VERTEX,
        })
    })
}
impl Frame {
    pub(super) fn prepare_paving(&mut self, clip: glam::Mat4, status: &mut Status) -> Result<()> {
        self.paving.clear();
        // Keep Source kind order. Transform the complete local bounds with the
        // actual sheared matrix so kerbs cannot cull the high edge of a grate.
        for (i, r) in [0.05, 0.6].into_iter().enumerate() {
            let bounds = [[-r, 0., -r], [r, 0.06, r]];
            let mut add = |matrix: [f32; 16]| -> Result<()> {
                let m = crate::city_cycles::affine(bytemuck::cast(matrix))?;
                status.paving_candidates[i] += 1;
                if !crate::city_cars::visible(bounds, clip * m) {
                    return Ok(());
                }
                ensure!(
                    self.paving.len() < CAPACITY,
                    "visible paving exceeds matrix reservation"
                );
                self.paving.push(matrix);
                status.paving_visible[i] += 1;
                Ok(())
            };
            for pin in &self.next_pins {
                if i == 0 {
                    for p in pin
                        .receipt
                        .mapped()
                        .iter()
                        .filter(|p| p.kind == Kind::Stolperstein)
                    {
                        add(p.matrix)?;
                    }
                } else {
                    for &m in pin.receipt.grates() {
                        add(m)?;
                    }
                }
            }
        }
        Ok(())
    }
}
impl ReadyBins {
    pub(super) fn draw_paving<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        index: usize,
    ) {
        let s = self.frame.status;
        if s.paving_visible == [0, 0] {
            return;
        }
        pass.set_vertex_buffer(0, self.paving[index].slice(..));
        let mut first = MAX_INSTANCES as u32;
        let mut start = 0;
        for (n, instances) in COUNTS[index].into_iter().zip(s.paving_visible) {
            if instances > 0 {
                pass.draw(start..start + n, first..first + instances as u32);
                stats.actor_draws += 1;
                stats.furniture_paving_draws += 1;
                stats.furniture_paving_instances += instances as u64;
                stats.triangles += u64::from(n / 3) * instances as u64;
                first += instances as u32;
            }
            start += n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_builder_payload_both_views_and_conservative_bounds() {
        let meta: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../assets/furniture-paving-v1.json"
        ))
        .unwrap();
        let digest = sop_world::asset_hash::sha256(SOURCE)
            .map(|b| format!("{b:02x}"))
            .concat();
        assert_eq!(meta["sha256"], digest);
        let mut at = 0;
        for (view, stride) in [44, 36].into_iter().enumerate() {
            for (i, r) in [0.05, 0.6].into_iter().enumerate() {
                let n = COUNTS[view][i] as usize;
                assert_eq!(meta["meshes"][view * 2 + i]["count"], n);
                let bytes = &SOURCE[at..at + n * stride];
                for v in bytes.chunks_exact(stride) {
                    let component =
                        |i: usize| f32::from_le_bytes(v[i * 4..i * 4 + 4].try_into().unwrap());
                    assert!(component(0).abs() <= r && component(2).abs() <= r);
                    assert!((0.0..=0.06).contains(&component(1)));
                    assert!((0..stride / 4).all(|j| component(j).is_finite()));
                }
                at += bytes.len();
            }
            if view == 0 {
                assert_eq!(at, STREET);
            }
        }
        assert_eq!(at, SOURCE.len());
    }
}
