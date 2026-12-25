//! Conservative tree rejection in each camera's own clip space.
//! All instance and geometry banks stay in Source order.
use super::frame::Packed;
use std::ops::Range;

type Bounds = [[f32; 3]; 2];

/// Bound the deformations in standing_trees.wgsl before applying the full
/// matrix, including actual fallen poses. Keep the unproven fitted street
/// wood and anchored sprays (4/5) in every view.
fn crown(tree: &Packed, shape: Bounds) -> Option<Bounds> {
    let m = &tree.matrix;
    if !matches!(tree.kind[0], 0..=3 | 6..=14)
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
    // Bare foliage can shrink to the centre. The fitted base never drops
    // below -stem, bounding the maximum stretch below .2.
    let fitted = (0.2 - (0.2 - shape[0][1].min(0.)) * ((0.2 + stem) / 0.76).max(1.))
        .min(-stem - 0.01);
    let (lo, hi, sway) = if matches!(tree.kind[0], 3 | 9 | 10 | 11) {
        // The shader fits a conifer between its foot, at -stem, and its top at 1.4. The bank's
        // bounds have room for the larger needles of a small tree.
        let k = ((1.4 + stem) / 3.4).max(1.);
        (1.4 - (1.4 - shape[0][1]) * k - 0.03, shape[1][1] + 0.03, 0.21)
    } else if tree.kind[0] < 4 {
        // No wind beyond the sway that bough crowns are already widened for.
        (fitted, shape[1][1].max(0.2), 0.)
    } else if tree.kind[0] < 8 {
        // The leaf sprays seen from above hang on the same boughs as the street
        // crowns, so they reach down to a tall trunk as those do.
        (fitted - 0.03, shape[1][1].max(0.2) + 0.03, 0.21)
    } else {
        // Every shrub vertex has part.y < -1.5 (checked against the
        // asset below). No stem fitting or droop. Bloom/leaf masks can
        // collapse to the origin. Reach <= 3, |swing| <= 1.9, storm <= 1,
        // so lean <= .1995 and |flutter| <= .025 even at peak wind.
        (shape[0][1].min(0.) - 0.03, shape[1][1].max(0.) + 0.03, 0.21)
    };
    let [x, y, z, at] = [0, 4, 8, 12].map(|i| glam::Vec3::new(m[i], m[i + 1], m[i + 2]));
    let centre = at + y * ((hi + lo) * 0.5);
    let half = x.abs() * (width(0) + sway)
        + z.abs() * (width(2) + sway)
        + y.abs() * ((hi - lo) * 0.5)
        + glam::Vec3::splat(0.5);
    let min = centre - half;
    let max = centre + half;
    (min.is_finite() && max.is_finite()).then_some([min.to_array(), max.to_array()])
}

// Skip whole groups of consecutive rows before walking individual instances.
// One cache per accepted picture, independent of camera, clock and weather.
const ROWS: usize = 32;
const MAX_BLOCKS: usize = super::frame::MAX_PACKED.div_ceil(ROWS);
// Usually about 10k rows. Retain the exact already-computed answers
// in at most 1 MiB. Longer ranges still use the same direct calculation.
const CACHE_ROWS: usize = if cfg!(windows) { (1 << 20) / size_of::<Option<Bounds>>() } else { 0 };
pub(super) const CPU_BYTES: usize =
    size_of::<Blocks>() + (MAX_BLOCKS + CACHE_ROWS) * size_of::<Option<Bounds>>();

pub(super) struct Blocks(Vec<Option<Bounds>>);
impl Blocks {
    pub(super) fn new() -> anyhow::Result<Self> {
        let mut blocks = Vec::new();
        blocks.try_reserve_exact(MAX_BLOCKS + CACHE_ROWS)?;
        Ok(Self(blocks))
    }

    pub(super) fn rebuild(&mut self, packed: &[Packed], source: &super::PreparedTrees) {
        let groups = packed.len().div_ceil(ROWS);
        self.0.clear();
        self.0.resize(groups, None);
        for (i, rows) in packed.chunks(ROWS).enumerate() {
            let mut lo = glam::Vec3::splat(f32::INFINITY);
            let mut hi = -lo;
            let mut known = true;
            for tree in rows {
                let bounds = source.parts().get(tree.kind[0] as usize)
                    .and_then(|part| crown(tree, part.bounds));
                if self.0.len() < groups + CACHE_ROWS {
                    self.0.push(bounds);
                }
                let Some([a, b]) = bounds else {
                    known = false;
                    if self.0.len() >= groups + CACHE_ROWS { break; }
                    continue;
                };
                lo = lo.min(glam::Vec3::from_array(a));
                hi = hi.max(glam::Vec3::from_array(b));
            }
            if known {
                self.0[i] = Some([lo.to_array(), hi.to_array()]);
            }
        }
    }
}

// Avoid introducing a draw for every gap between neighbours. Short gaps
// are painted normally. Even an alternating pathological layout can split
// a part at most 24 times. Extra work always falls back to the full tail.
fn runs(range: Range<u32>, visible: impl Iterator<Item = u32>, mut emit: impl FnMut(Range<u32>)) {
    let mut first = None;
    let mut end = range.start;
    let mut splits = 0;
    for i in visible {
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
    blocks: &Blocks,
    packed: &[Packed],
    range: Range<u32>,
    shape: Bounds,
    projection: &[[f32; 4]; 4],
    hidden: impl Fn(Bounds) -> bool,
    emit: impl FnMut(Range<u32>),
) {
    let matrix = glam::Mat4::from_cols_array_2d(projection);
    let (groups, cached) = blocks.0.split_at(packed.len().div_ceil(ROWS));
    let stride = ROWS as u32;
    let visible = (range.start / stride..range.end.div_ceil(stride))
        .flat_map(|i| {
            let end = range.end.min((i + 1) * stride);
            let outside = groups[i as usize]
                .is_some_and(|b| !sop_world::chunks::bounds_visible(b, matrix));
            let start = if outside { end } else { range.start.max(i * stride) };
            start..end
        })
        .filter(|&i| {
            let i = i as usize;
            let Some(bounds) = cached.get(i).copied().unwrap_or_else(|| crown(&packed[i], shape)) else {
                return true;
            };
            sop_world::chunks::bounds_visible(bounds, matrix) && !hidden(bounds)
        });
    runs(range.clone(), visible, emit);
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
            (7..70).filter(|&i| matches!(i, 10 | 12 | 20 | 29 | 31)),
            |r| spans.push(r),
        );
        assert_eq!(spans, [10..21, 29..32]);
        runs(11..17, std::iter::empty(), |_| panic!("hidden"));
        spans.clear();
        runs(7..501, (7..501).filter(|i| i % 10 == 0), |r| spans.push(r));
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
        for part in &source.parts()[..3] {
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
    fn canopy_and_shrub_bounds_cover_wind_bloom_and_fallen_poses() -> anyhow::Result<()> {
        let source = PreparedTrees::prepare()?;
        for part in &source.parts()[6..9] {
            let mut tree = Packed::zeroed();
            let matrix = Mat4::from_scale_rotation_translation(
                Vec3::new(4.5, 6., 3.),
                Quat::from_rotation_z(1.38) * Quat::from_rotation_y(0.7),
                Vec3::new(-4062., 20., -1436.),
            );
            tree.matrix = matrix.to_cols_array();
            tree.kind[0] = part.kind as u32;
            tree.outline = [[1.35; 4]; 2];
            // A tall trunk: the crowns of trees, unlike shrubs, stretch down to it.
            let stem = 2.;
            tree.color_year[3] = 4. * 128. * stem;
            let stretch = if part.kind < 8 { ((0.2 + stem) / 0.76).max(1.) } else { 1. };
            let [lo, hi] = crown(&tree, part.bounds).unwrap().map(Vec3::from_array);
            for &index in &source.indices()[part.first as usize..(part.first + part.count) as usize] {
                let v = &source.vertices()[index as usize];
                assert!(v.part[1] < -1.5);
                assert!(((1. - v.part[0]) * v.uv[1]).abs() <= 1.);
                assert!((0..3).all(|k| v.position[k] >= part.bounds[0][k]
                    && v.position[k] <= part.bounds[1][k]));
                for scale in [0., 1., 1.35] {
                    let mut p = if scale == 0. {
                        Vec3::ZERO
                    } else {
                        Vec3::from_array(v.position) * Vec3::new(scale, 1., scale)
                    };
                    if p.y < 0.2 {
                        p.y = 0.2 - (0.2 - p.y) * stretch;
                    }
                    for x in [-0.1995, 0.1995] {
                        for y in [-0.025, 0.025] {
                            for z in [-0.1995, 0.1995] {
                                let at = matrix.transform_point3(p + Vec3::new(x, y, z));
                                assert!(at.cmpge(lo).all() && at.cmple(hi).all());
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// As the shader places a conifer or bush: stretched to the ground, its needles larger on
    /// a small one, and swaying.
    #[test]
    fn conifer_and_bush_bounds_cover_every_size_and_fall() -> anyhow::Result<()> {
        let source = PreparedTrees::prepare()?;
        for part in source.parts().iter().filter(|p| p.kind == 3 || p.kind > 8) {
            let bush = part.kind > 11;
            for (radius, stem, angle) in [(0.5, 0.9, 0.), (1.2, 1.8, 0.4), (3.5, 2.6, 1.4), (4., 7., 0.)] {
                let matrix = Mat4::from_scale_rotation_translation(
                    Vec3::new(radius, radius * 1.3, radius),
                    Quat::from_rotation_z(angle) * Quat::from_rotation_y(0.7),
                    Vec3::new(-4062., 20., -1436.),
                );
                let mut tree = Packed::zeroed();
                tree.matrix = matrix.to_cols_array();
                tree.kind[0] = part.kind as u32;
                tree.outline = [[1.35; 4]; 2];
                tree.color_year[3] = 1. + if bush { 0. } else { 4. * (stem * 128_f32).round() };
                let [lo, hi] = crown(&tree, part.bounds).unwrap().map(Vec3::from_array);
                let k = if bush { 1. } else { (1.4 + stem) / 3.4 };
                let size = (radius / if bush { 1.2 } else { 2.8 }).powf(-0.6).clamp(0.8, 1.35);
                for &index in &source.indices()[part.first as usize..(part.first + part.count) as usize] {
                    let v = &source.vertices()[index as usize];
                    assert!(v.part[1] == -6.);
                    let at = Vec3::from_array(v.position);
                    let held = if v.part[0] > 0.45 { at } else { Vec3::from_array(v.anchor) };
                    let root = Vec3::new(held.x * 1.35, 1.4 - (1.4 - held.y) * k, held.z * 1.35);
                    for size in if matches!(part.kind, 3 | 11) { [0., 1.] } else { [0., size] } {
                        for sway in [-0.1995, 0.1995] {
                            let at = matrix.transform_point3(root + (at - held) * size + Vec3::new(sway, sway * 0.1, sway));
                            assert!(at.cmpge(lo).all() && at.cmple(hi).all(), "{} {at} {lo} {hi}", part.kind);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn low_sun_keeps_caster_behind_eye_and_tracks_replacement() -> anyhow::Result<()> {
        let source = PreparedTrees::prepare()?;
        let main = Mat4::perspective_rh(1., 1., 0.1, 200.);
        let sun = Mat4::orthographic_rh(-10., 10., -10., 10., 0.5, 1400.)
            * Mat4::look_at_rh(Vec3::new(0., 25., 500.), Vec3::ZERO, Vec3::Y);
        let mut blocks = Blocks::new()?;
        let mut trees = [Packed::zeroed(); ROWS * 2 + 1];
        let shown = |blocks: &Blocks, trees: &[Packed], projection: Mat4| {
            let mut ranges = Vec::new();
            draw_ranges(
                blocks,
                trees,
                0..trees.len() as u32,
                source.parts()[8].bounds,
                &projection.to_cols_array_2d(),
                |_| false,
                |r| ranges.push(r),
            );
            ranges
        };
        for tree in &mut trees {
            tree.kind[0] = 8;
            tree.matrix = Mat4::from_translation(Vec3::new(500., 4., 80.)).to_cols_array();
        }
        blocks.rebuild(&trees, &source);
        assert!(shown(&blocks, &trees, sun).is_empty());
        trees[ROWS].matrix[12] = 0.;
        trees[ROWS * 2].matrix[12] = 11.; // Crown intersects the right edge.
        blocks.rebuild(&trees, &source);
        assert!(shown(&blocks, &trees, main).is_empty());
        let i = ROWS as u32;
        assert_eq!(shown(&blocks, &trees, sun), [i..i + 1, 2 * i..2 * i + 1]);
        Ok(())
    }

    #[test]
    fn reflected_view_keeps_crowns_above_the_main_camera_and_behind_it() -> anyhow::Result<()> {
        use crate::source_mirror::{MirrorFrame, ViewInput};
        let source = PreparedTrees::prepare()?;
        let mut blocks = Blocks::new()?;
        let mut trees = [Packed::zeroed(); ROWS * 3];
        for tree in &mut trees {
            tree.kind[0] = 8;
            tree.matrix = Mat4::from_translation(Vec3::new(500., 4., 80.)).to_cols_array();
        }
        let eye = Vec3::new(0., 1.6, 0.);
        let target = Vec3::new(0., -3., -10.);
        let perspective = Mat4::perspective_rh(40f32.to_radians(), 1., 0.1, 200.);
        let main = perspective * Mat4::look_at_rh(eye, target, Vec3::Y);
        let mirror = MirrorFrame::new(ViewInput {
            eye: eye.as_dvec3().to_array(),
            target: target.as_dvec3().to_array(),
            up: [0., 1., 0.],
            fov: 40.,
            near: 0.1,
        }, [800, 800], 0.)?;
        let behind = Mat4::perspective_rh(std::f32::consts::FRAC_PI_2, 1., 0.5, 120.)
            * Mat4::look_at_rh(eye, eye + Vec3::Z, -Vec3::Y);
        trees[ROWS].matrix = Mat4::from_translation(Vec3::new(0., 12., -25.)).to_cols_array();
        trees[ROWS * 2].matrix = Mat4::from_translation(Vec3::new(0., 4., 20.)).to_cols_array();
        blocks.rebuild(&trees, &source);
        let shown = |projection: &[[f32; 4]; 4]| {
            let mut ranges = Vec::new();
            draw_ranges(
                &blocks, &trees, 0..trees.len() as u32, source.parts()[8].bounds,
                projection, |_| false, |r| ranges.push(r),
            );
            ranges
        };
        let i = ROWS as u32;
        assert!(shown(&main.to_cols_array_2d()).is_empty());
        assert_eq!(shown(&mirror.view_projection), [i..i + 1]);
        assert_eq!(shown(&behind.to_cols_array_2d()), [2 * i..2 * i + 1]);
        Ok(())
    }

    #[test]
    fn cached_and_direct_crowns_emit_identical_ranges() -> anyhow::Result<()> {
        let source = PreparedTrees::prepare()?;
        for (i, part) in source.parts().iter().enumerate() {
            assert_eq!(i, part.kind as usize);
        }
        let total = CACHE_ROWS.max(ROWS * 4) + ROWS + 3;
        let mut trees = vec![Packed::zeroed(); total];
        for (i, tree) in trees.iter_mut().enumerate() {
            tree.kind[0] = 8;
            let x = if i / ROWS % 3 == 0 { 500. } else { (i % 43) as f32 - 20. };
            tree.matrix = Mat4::from_translation(Vec3::new(x, 4., 80.)).to_cols_array();
        }
        trees[ROWS - 1].matrix[0] = f32::NAN;
        let mut blocks = Blocks::new()?;
        blocks.rebuild(&trees, &source);
        let groups = total.div_ceil(ROWS);
        assert_eq!(blocks.0.len(), groups + CACHE_ROWS);
        let direct = Blocks(vec![None; groups]);
        let shape = source.parts()[8].bounds;
        for (row, cached) in trees.iter().zip(&blocks.0[groups..]) {
            assert_eq!(*cached, crown(row, shape));
        }
        let eye = Mat4::perspective_rh(1., 1., 0.1, 200.) * Mat4::from_rotation_y(3.);
        let sun = Mat4::orthographic_rh(-10., 10., -10., 10., 0.5, 1400.)
            * Mat4::look_at_rh(Vec3::new(0., 25., 500.), Vec3::ZERO, Vec3::Y);
        for projection in [eye, sun] {
            for range in [
                0..total,
                7..7,
                ROWS - 1..ROWS * 3 + 1,
                CACHE_ROWS.saturating_sub(36)..total,
            ] {
                let shown = |b: &Blocks| {
                    let mut spans = Vec::new();
                    draw_ranges(
                        b, &trees, range.start as u32..range.end as u32, shape,
                        &projection.to_cols_array_2d(), |b| b[1][0] < -7.,
                        |r| spans.push(r),
                    );
                    spans
                };
                assert_eq!(shown(&blocks), shown(&direct));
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
        let blocks = Blocks(vec![None]);
        draw_ranges(
            &blocks,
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
            &blocks,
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
