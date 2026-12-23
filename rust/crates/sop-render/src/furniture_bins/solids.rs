//! Cabinets, parking machines and post boxes that can be knocked over. The benches keep
//! their poses; the street props' bank has their models, in makes and levels of detail.
use super::*;
use sop_world::{
    models::furniture_solids::{ALL, Family},
    native_bins::street_props::{MESHES, Model, VERTICES},
};

const CABINETS: [Model; 4] = [Model::Cabinet, Model::CabinetSilver, Model::CabinetTelecom, Model::CabinetBlue];
/// Poses of each family by make and level, in the order that they are drawn.
pub(crate) type Counts = [[u32; 12]; 3];

/// Which models stand for a family, if these do.
pub(crate) fn models(family: Family) -> Option<(usize, &'static [Model])> {
    match family {
        Family::Cabinet => Some((0, &CABINETS)),
        Family::ParkingMachine => Some((1, &[Model::ParkingMachine])),
        Family::PostBox => Some((2, &[Model::PostBox])),
        _ => None,
    }
}
pub(crate) fn bounds(family: Family) -> Option<[[f32; 3]; 2]> {
    models(family).map(|(_, m)| {
        let mut all = MESHES[m[0] as usize].bounds;
        for m in &m[1..] {
            let b = MESHES[*m as usize].bounds;
            for i in 0..3 {
                all[0][i] = all[0][i].min(b[0][i]);
                all[1][i] = all[1][i].max(b[1][i]);
            }
        }
        all
    })
}
/// Writes the make and its prints into the unused affine row; `sort` takes the make out.
pub(crate) fn mark(m: &mut [[f32; 4]; 4], family: Family, row: u32, eye: glam::Vec3, street: bool) -> bool {
    let Some((_, models)) = models(family) else { return false };
    let own = (row ^ 0x5bd1).wrapping_mul(0x9e37_79b1);
    // Two in five are the plain grey ones.
    let make = [0, 0, 1, 1, 2, 2, 3, 0, 1, 0][(own >> 24) as usize % 10].min(models.len() - 1);
    let mesh = &MESHES[models[make] as usize];
    let away = eye.distance(glam::Vec3::from_slice(&m[3][..3]));
    let level = if !street || away > mesh.middle { 2 } else { usize::from(away > mesh.near) };
    m[0][3] = ((own >> 8) % 1024) as f32;
    m[1][3] = 0.;
    m[2][3] = (make * 3 + level) as f32;
    true
}
/// Orders each family's poses by make and level, where the families already lie together.
pub(crate) fn sort(families: [u32; ALL.len()], poses: &mut [[[f32; 4]; 4]]) -> Counts {
    let mut counts = Counts::default();
    let mut start = 0;
    for (family, n) in ALL.into_iter().zip(families) {
        let all = &mut poses[start..start + n as usize];
        start += n as usize;
        let Some((at, _)) = models(family) else { continue };
        all.sort_unstable_by_key(|m| m[2][3] as u32);
        for m in all {
            counts[at][m[2][3] as usize] += 1;
            m[2][3] = 0.;
        }
    }
    counts
}
impl ReadyBins {
    /// From the poses of the benches' current frame. The caller has set the camera's group,
    /// or the sun's.
    pub(crate) fn draw_solids<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, benches: &crate::furniture_benches::Status, stats: &mut DrawStats, shadow: bool) {
        if benches.solids == Counts::default() {
            return;
        }
        self.bind_props(p, shadow, false);
        let mut base = benches.first_instance as u32;
        for (family, n) in ALL.into_iter().zip(benches.families) {
            let Some((at, models)) = models(family) else {
                base += n;
                continue;
            };
            for (k, instances) in benches.solids[at].into_iter().enumerate().filter(|c| c.1 > 0) {
                let [start, count] = MESHES[models[k / 3] as usize].ranges[k % 3];
                p.draw_indexed(start..start + count, 0, base..base + instances);
                base += instances;
                stats.actor_draws += 1;
                stats.furniture_bench_draws += 1;
                stats.furniture_bench_instances += u64::from(instances);
                stats.triangles += u64::from(count / 3) * u64::from(instances);
            }
        }
    }
    pub(super) fn bind_props<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, shadow: bool, panes: bool) {
        let pipeline = &self.pipelines[if panes { 3 } else { 2 }];
        if shadow {
            p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(pipeline));
        } else {
            p.set_pipeline(pipeline);
        }
        p.set_bind_group(1, &self.pose_bind, &[]);
        p.set_bind_group(2, &self.props_bank.bind, &[]);
        let split = VERTICES as u64 * props::STRIDE;
        p.set_vertex_buffer(0, self.props_bank.mesh().slice(..split));
        p.set_index_buffer(self.props_bank.mesh().slice(split..), wgpu::IndexFormat::Uint32);
    }
}

#[test]
fn every_pose_is_drawn_once_with_its_own_make() {
    let mut families = [0; ALL.len()];
    let mut poses = Vec::new();
    let eye = glam::Vec3::ZERO;
    for (i, family) in ALL.into_iter().enumerate() {
        for k in 0..23u32 {
            let mut m = glam::Mat4::from_translation(glam::vec3(k as f32 * 4., 0., i as f32)).to_cols_array_2d();
            assert_eq!(mark(&mut m, family, k * 77 + i as u32, eye, true), models(family).is_some());
            poses.push(m);
            families[i] += 1;
        }
    }
    let counts = sort(families, &mut poses);
    assert!(counts.iter().all(|c| c.iter().sum::<u32>() == 23));
    // More than one make of cabinet, and near ones apart from far ones.
    assert!(counts[0].chunks(3).filter(|c| c.iter().sum::<u32>() > 0).count() > 1);
    assert!(counts[1][0] > 0 && counts[1][2] > 0 && counts[1][3..].iter().all(|n| *n == 0));
    assert!(poses.iter().all(|m| m[2][3] == 0. && m[3][3] == 1.));
}
