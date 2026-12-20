//! A published page can reject primary chunks together. Only the ordinary
//! unshifted main pass uses this bound, never ground depth or secondary views.
use glam::{Mat4, Vec3, Vec4};

type Bounds = [[f32; 3]; 2];

pub(super) fn union(chunks: impl Iterator<Item = Bounds>) -> Option<Bounds> {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for [a, b] in chunks {
        let (a, b) = (Vec3::from_array(a), Vec3::from_array(b));
        if !a.is_finite() || !b.is_finite() || !a.cmple(b).all() {
            return None;
        }
        lo = lo.min(a);
        hi = hi.max(b);
    }
    lo.is_finite().then_some([lo.to_array(), hi.to_array()])
}

impl super::Page {
    pub(crate) fn primary_outside(&self, matrix: [[f32; 4]; 4]) -> bool {
        static DIRECT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *DIRECT.get_or_init(|| std::env::var_os("SOP_DIRECT_WORLD_CHUNKS").is_some()) {
            return false;
        }
        self.primary_bounds
            .is_some_and(|bounds| outside(bounds, Mat4::from_cols_array_2d(&matrix)))
    }
}

fn outside([lo, hi]: Bounds, m: Mat4) -> bool {
    if !m.is_finite() {
        return false;
    }
    // Bound each clip coordinate independently in the exact operation order
    // of sop_world::chunks::bounds_visible. Taking extrema before addition
    // keeps every child corner enclosed even with f32 cancellation.
    let axis = |v: Vec4, i: usize| {
        let (a, b) = (v * lo[i], v * hi[i]);
        (a.min(b), a.max(b))
    };
    let (x0, x1) = axis(m.x_axis, 0);
    let (y0, y1) = axis(m.y_axis, 1);
    let (z0, z1) = axis(m.z_axis, 2);
    let min = x0 + y0 + z0 + m.w_axis;
    let max = x1 + y1 + z1 + m.w_axis;
    if !min.is_finite() || !max.is_finite() {
        return false;
    }
    // Largest W magnitude gives the most permissive child tolerance.
    let tolerance = (1.0 + min.w.abs().max(max.w.abs())) * -0.0001;
    max.x + max.w < tolerance
        || max.w - min.x < tolerance
        || max.y + max.w < tolerance
        || max.w - min.y < tolerance
        || max.z < tolerance
        || max.w - min.z < tolerance
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::chunks::bounds_visible;

    #[test]
    fn uncertain_pages_fall_back() {
        let good = [[8.0; 3], [9.0; 3]];
        assert_eq!(union(std::iter::empty()), None);
        for bad in [[[f32::NAN; 3], [1.0; 3]], [[0.0; 3], [f32::INFINITY; 3]], [good[1], good[0]]] {
            assert_eq!(union([good, bad].into_iter()), None);
        }
        assert!(!outside(good, Mat4::from_cols_array(&[f32::NAN; 16])));
        assert!(!outside(good, Mat4::from_scale(Vec3::splat(f32::MAX))));
        assert!(!outside([[1.0001, 0.0, 0.5]; 2], Mat4::IDENTITY));
    }

    #[test]
    fn page_rejection_preserves_ordered_chunk_visibility() {
        let projection = Mat4::perspective_rh(1.0, 1.77, 0.1, 4000.0);
        let mut rejected = 0;
        let mut mixed = 0;
        for i in -32..=32 {
            let origin = Vec3::new(i as f32 * 16.0, -3.0, -100.0);
            let chunks = std::array::from_fn::<_, 16, _>(|j| {
                let p = origin + Vec3::new(j as f32 * 3.0, 0.0, j as f32);
                [p.to_array(), (p + Vec3::new(4.0, 30.0, 6.0)).to_array()]
            });
            let page = union(chunks.into_iter()).unwrap();
            for step in 0..64 {
                let view = Mat4::from_rotation_y(step as f32 * 0.1);
                for m in [projection * view, Mat4::orthographic_rh(-60., 60., -50., 50., 0.1, 800.) * view] {
                    let skip = outside(page, m);
                    let direct = chunks.map(|b| bounds_visible(b, m));
                    assert_eq!(chunks.map(|b| !skip && bounds_visible(b, m)), direct);
                    rejected += usize::from(skip);
                    mixed += usize::from(direct.contains(&true) && direct.contains(&false));
                }
            }
        }
        assert!(rejected > 0 && mixed > 0);
    }
}
