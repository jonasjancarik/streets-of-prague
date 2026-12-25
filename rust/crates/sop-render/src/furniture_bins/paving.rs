//! Permanent Source furniture. Both banks share the existing atlas, pipelines,
//! ticket pins and the same camera transaction as the mapped bins. The tail
//! of the matrix buffer is disjoint from bin and bench writes.
use super::*;
use sop_world::furniture_placement::Kind;
use wgpu::util::DeviceExt;

/// The paving stone and the tree grate (assets/furniture/grate.py).
const SOURCE: &[u8; 195576] = include_bytes!("../../../../assets/furniture-paving-v2.bin");
const FIXED: &[u8; 216120] = include_bytes!("../../../../assets/furniture-fixed-v1.bin");
const FIXED_STREET: usize = (366 + 3204 + 1224) * 44;
const KINDS: [Kind; 5] = [
    Kind::Stolperstein,
    Kind::TreeGrate,
    Kind::WallPostBox,
    Kind::AdvertisingColumn,
    Kind::DrinkingFountain,
];
const BOUNDS: [[[f32; 3]; 2]; 5] = [
    [[-0.05, 0., -0.05], [0.05, 0.06, 0.05]],
    [[-0.6, 0., -0.6], [0.6, 0.06, 0.6]],
    [[-0.19, 0.89, -0.15], [0.19, 1.4, 0.15]],
    [[-0.7, -0.001, -0.7], [0.7, 3.56, 0.7]],
    [[-0.24, 0., -0.24], [0.24, 1.07, 0.24]],
];
impl Status {
    pub(super) fn has_fixed_furniture(&self) -> bool {
        self.street_visible!=0 || self.props_visible != 0 || self.paving_visible != [0; 2] || self.fixed_visible != [0; 3]
    }
}
const STREET: usize = (72 + 4314) * 44;
pub(super) const CAPACITY: usize = 8192;
/// Tree grates are drawn as far as they can be made out, from above and on foot (m), and
/// leave half the room to the rest of the street.
const GRATE_REACH: [f32; 2] = [300., 110.];
const GRATES: usize = CAPACITY / 2;
pub(super) const GRATE_BOUNDS: [[f32; 3]; 2] = BOUNDS[1];
pub(super) const POSE_BYTES: u64 = ((MAX_INSTANCES + CAPACITY) * 64) as u64;
pub(super) const GPU_BYTES: u64 = (SOURCE.len() + FIXED.len()) as u64;
const COUNTS: [[u32; 5]; 2] = [[72, 4314, 366, 3204, 1224], [36, 36, 36, 72, 36]];
pub(super) fn upload(device: &wgpu::Device) -> [wgpu::Buffer; 4] {
    [
        &SOURCE[..STREET],
        &SOURCE[STREET..],
        &FIXED[..FIXED_STREET],
        &FIXED[FIXED_STREET..],
    ]
    .map(|contents| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Source fixed furniture and paving"),
            contents,
            usage: wgpu::BufferUsages::VERTEX,
        })
    })
}
impl Frame {
    pub(super) fn prepare_paving(&mut self, clip: glam::Mat4, status: &mut Status, accepted: bool) -> Result<()> {
        self.paving.clear();
        let mut hidden_grates = 0;
        // Preserve Source row order within each kind. Transform the complete local bounds with the
        // actual sheared matrix so kerbs cannot cull the high edge of a grate.
        for (i, (kind, bounds)) in KINDS.into_iter().zip(BOUNDS).enumerate() {
            let mut add = |matrix: [f32; 16]| -> Result<()> {
                let m = fixed_transform(matrix, accepted)?;
                if i < 2 {
                    status.paving_candidates[i] += 1;
                } else {
                    status.fixed_candidates[i - 2] += 1;
                }
                if !crate::city_cars::visible(bounds, clip * m) {
                    return Ok(());
                }
                if kind == Kind::TreeGrate
                    && ((clip * m.w_axis).w > GRATE_REACH[usize::from(status.street)] || status.paving_visible[1] >= GRATES)
                {
                    return Ok(());
                }
                ensure!(
                    self.paving.len() < CAPACITY,
                    "visible fixed furniture exceeds matrix reservation"
                );
                let mut matrix=matrix;
                if kind==Kind::AdvertisingColumn && status.street{matrix[3]=16.;}
                self.paving.push(matrix);
                if i < 2 {
                    status.paving_visible[i] += 1;
                } else {
                    status.fixed_visible[i - 2] += 1;
                }
                Ok(())
            };
            for pin in &self.next_pins {
                if kind != Kind::TreeGrate {
                    if !pin.has(kind as u32) || props::replaces(kind) { continue; }
                    for p in pin.receipt.mapped().iter().filter(|p| p.kind == kind) {
                        add(p.matrix)?;
                    }
                } else if accepted && pin.scenery_hidden {
                    // First use still validates every transform. Keep the candidate census.
                    hidden_grates += pin.receipt.grates().len();
                } else {
                    for &m in pin.receipt.grates() {
                        add(m)?;
                    }
                }
            }
        }
        status.paving_candidates[1] += hidden_grates;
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
        if !s.has_fixed_furniture() {
            return;
        }
        let mut first = MAX_INSTANCES as u32;
        let mut start = 0;
        for (i, (n, instances)) in COUNTS[index]
            .into_iter()
            .zip(s.paving_visible.into_iter().chain(s.fixed_visible))
            .enumerate()
        {
            if i == 2 {
                start = 0;
            }
            if instances > 0 {
                if index==0 && i==3{pass.set_bind_group(2,self.street_bank.prints(),&[]);}
                pass.set_vertex_buffer(0, self.paving[index + usize::from(i >= 2) * 2].slice(..));
                pass.draw(start..start + n, first..first + instances as u32);
                if index==0 && i==3{pass.set_bind_group(2,&self.material_bind,&[]);}
                stats.actor_draws += 1;
                if i < 2 {
                    stats.furniture_paving_draws += 1;
                    stats.furniture_paving_instances += instances as u64;
                } else {
                    stats.furniture_fixed_draws += 1;
                    stats.furniture_fixed_instances += instances as u64;
                }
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
        for (source, json, street, range) in [
            (
                &SOURCE[..],
                include_str!("../../../../assets/furniture-paving-v2.json"),
                STREET,
                0..2,
            ),
            (
                &FIXED[..],
                include_str!("../../../../assets/furniture-fixed-v1.json"),
                FIXED_STREET,
                2..5,
            ),
        ] {
            let meta: serde_json::Value = serde_json::from_str(json).unwrap();
            let digest = sop_world::asset_hash::sha256(source)
                .map(|b| format!("{b:02x}"))
                .concat();
            assert_eq!(meta["sha256"], digest);
            let mut at = 0;
            for (view, stride) in [44, 36].into_iter().enumerate() {
                for (mesh, i) in range.clone().enumerate() {
                    let n = COUNTS[view][i] as usize;
                    let info = &meta["meshes"][view * range.len() + mesh];
                    assert_eq!(info["count"], n);
                    assert_eq!(info["kind"], KINDS[i] as u8);
                    let bytes = &source[at..at + n * stride];
                    for v in bytes.chunks_exact(stride) {
                        let component =
                            |i: usize| f32::from_le_bytes(v[i * 4..i * 4 + 4].try_into().unwrap());
                        for axis in 0..3 {
                            assert!(
                                (BOUNDS[i][0][axis]..=BOUNDS[i][1][axis])
                                    .contains(&component(axis))
                            );
                        }
                        assert!((0..stride / 4).all(|j| component(j).is_finite()));
                    }
                    at += bytes.len();
                }
                if view == 0 {
                    assert_eq!(at, street);
                }
            }
            assert_eq!(at, source.len());
        }
    }
}
