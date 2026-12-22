//! Conservative main-camera rejection for the base crown meshes in
//! standing_trees.wgsl. All instance and geometry banks stay in Source order.
use super::frame::Packed;
use std::ops::Range;

type Bounds = [[f32; 3]; 2];

/// Kinds 0..3 have no wind or flutter. Bare foliage can shrink to the
/// centre, outlines only scale X/Z, and litter and trunk feet use the stem.
/// The fitted base never drops below -stem, so this also bounds the maximum
/// stretch below .2. Transform the whole box, including actual fallen poses.
fn crown(tree: &Packed, shape: Bounds) -> Option<Bounds> {
    let m = &tree.matrix;
    // The overhead leaf sprays, 6 and 7, sit inside bounds widened for their sway.
    if !matches!(tree.kind[0], 0..4 | 6 | 7)
        || !tree.color_year[3].is_finite()
        || !m.iter().all(|v| v.is_finite())
        || m[3] != 0.
        || m[7] != 0.
        || m[11] != 0.
        || m[15] != 1.
    {
        return None;
    }
    let stem = (tree.color_year[3] / 4.).floor() / 128.;
    if stem < 0. {
        return None;
    }
    let mut scale = 1f32;
    for &v in tree.outline.iter().flatten() {
        if !v.is_finite() {
            return None;
        }
        scale = scale.max(v.abs());
    }
    // outline() linearly blends adjacent sectors. Pad for angle and
    // interpolation roundoff, then add half a metre in world space.
    let width = |i: usize| shape[0][i].abs().max(shape[1][i].abs()) * (scale * 1.001);
    let lo = (0.2 - (0.2 - shape[0][1].min(0.)) * ((0.2 + stem) / 0.76).max(1.)).min(-stem - 0.01);
    let hi = shape[1][1].max(0.2);
    let [x, y, z, at] = [0, 4, 8, 12].map(|i| glam::Vec3::new(m[i], m[i + 1], m[i + 2]));
    let centre = at + y * ((hi + lo) * 0.5);
    let half = x.abs() * width(0)
        + z.abs() * width(2)
        + y.abs() * ((hi - lo) * 0.5)
        + glam::Vec3::splat(0.5);
    let min = centre - half;
    let max = centre + half;
    (min.is_finite() && max.is_finite()).then_some([min.to_array(), max.to_array()])
}

// Avoid introducing a draw for every gap between neighbours. Short gaps
// are painted normally. Even an alternating pathological layout can split
// a part at most 24 times. Extra work always falls back to the full tail.
fn runs(range: Range<u32>, mut shown: impl FnMut(u32) -> bool, mut emit: impl FnMut(Range<u32>)) {
    let mut first = None;
    let mut end = range.start;
    let mut splits = 0;
    for i in range.clone() {
        if !shown(i) {
            continue;
        }
        if i - end >= 8
            && let Some(start) = first.take()
        {
            emit(start..end);
            splits += 1;
            if splits == 24 {
                emit(i..range.end);
                return;
            }
        }
        first.get_or_insert(i);
        end = i + 1;
    }
    if let Some(start) = first {
        emit(start..end);
    }
}

/// A box round every crown of one map tile, for pictures whose own bounds are known.
pub(super) fn around(packed: &[Packed], shape: Bounds) -> Option<Bounds> {
    packed.iter().try_fold([[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]], |mut all, tree| {
        let own = crown(tree, shape)?;
        for k in 0..3 {
            all[0][k] = all[0][k].min(own[0][k]);
            all[1][k] = all[1][k].max(own[1][k]);
        }
        Some(all)
    })
}

pub(super) fn draw_ranges(
    packed: &[Packed],
    range: Range<u32>,
    shape: Bounds,
    projection: &[[f32; 4]; 4],
    hidden: impl Fn(Bounds) -> bool,
    emit: impl FnMut(Range<u32>),
) {
    let matrix = glam::Mat4::from_cols_array_2d(projection);
    runs(
        range,
        |i| {
            let Some(bounds) = crown(&packed[i as usize], shape) else {
                return true;
            };
            sop_world::chunks::bounds_visible(bounds, matrix) && !hidden(bounds)
        },
        emit,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::standing_trees::PreparedTrees;
    use bytemuck::Zeroable;
    use glam::{Mat4, Quat, Vec3};

    #[test]
    fn exact_order_short_gaps_and_bounded_splits() {
        let mut spans = Vec::new();
        runs(
            7..70,
            |i| matches!(i, 10 | 12 | 20 | 29 | 31),
            |r| spans.push(r),
        );
        assert_eq!(spans, [10..21, 29..32]);
        runs(11..17, |_| false, |_| panic!("hidden"));
        spans.clear();
        runs(7..501, |i| i % 10 == 0, |r| spans.push(r));
        assert_eq!(spans.len(), 25);
        assert!(spans.windows(2).all(|p| p[0].end <= p[1].start));
        assert!(
            (10..501)
                .step_by(10)
                .all(|i| spans.iter().any(|r| r.contains(&i)))
        );
    }

    #[test]
    fn actual_full_and_simple_indices_fit_even_after_a_fall() -> anyhow::Result<()> {
        let source = PreparedTrees::prepare()?;
        for part in &source.parts()[..4] {
            for [first, count] in [[part.first, part.count]].into_iter().chain(part.simple) {
                for angle in [0., 1.4] {
                    let rotation = Quat::from_rotation_z(angle) * Quat::from_rotation_y(1.13);
                    let matrix = Mat4::from_scale_rotation_translation(
                        Vec3::new(4.5, 6., 3.),
                        rotation,
                        Vec3::new(-4062., 20., -1436.),
                    );
                    let mut tree = Packed::zeroed();
                    tree.matrix = matrix.to_cols_array();
                    tree.kind[0] = part.kind as u32;
                    tree.color_year[3] = 4. * 128. * 2.;
                    tree.outline = [[1.35; 4]; 2];
                    let [lo, hi] = crown(&tree, part.bounds).unwrap().map(Vec3::from_array);
                    for &index in &source.indices()[first as usize..(first + count) as usize] {
                        let v = &source.vertices()[index as usize];
                        assert!((0..3).all(|k| v.position[k] >= part.bounds[0][k]
                            && v.position[k] <= part.bounds[1][k]));
                        for shrink in [0.15, 1.] {
                            let mut p = Vec3::from_array(v.position) * shrink;
                            p.x *= 1.35;
                            p.z *= 1.35;
                            if v.tuft[2] < -3.5 {
                                p.y = 0.02 - 2.;
                            } else if v.tuft[2] < -2.5 {
                                p.y = -2.01;
                            } else if p.y < 0.2 {
                                p.y = 0.2
                                    - (0.2 - p.y)
                                        * ((0.2 - (2.52_f32 * 0.17).max(2.2 / 6.) + 2.) / 0.76)
                                            .max(1.);
                            }
                            let at = matrix.transform_point3(p);
                            assert!(at.cmpge(lo).all() && at.cmple(hi).all());
                        }
                    }
                    tree.matrix[12] = f32::NAN;
                    assert!(crown(&tree, part.bounds).is_none());
                }
            }
        }
        Ok(())
    }

    #[test]
    fn retain_unproven_pictures_and_edge_crossings() {
        let mut trees = [Packed::zeroed(); 5];
        for (i, p) in trees.iter_mut().enumerate() {
            p.matrix = Mat4::from_translation(Vec3::new([50., 1.5, 0., 0., 50.][i], 0., 0.5))
                .to_cols_array();
        }
        trees[2].matrix[0] = f32::NAN;
        trees[3].kind[0] = 4;
        let mut ranges = Vec::new();
        let bounds = [[-1.; 3], [1.; 3]];
        draw_ranges(
            &trees,
            0..5,
            bounds,
            &Mat4::IDENTITY.to_cols_array_2d(),
            |_| false,
            |r| ranges.push(r),
        );
        assert_eq!(ranges, [1..4]);
        ranges.clear();
        draw_ranges(
            &trees,
            0..5,
            bounds,
            &Mat4::IDENTITY.to_cols_array_2d(),
            |_| true,
            |r| ranges.push(r),
        );
        assert_eq!(ranges, [2..4]);
    }
}
