//! Approximate a street canyon with the two most relevant surveyed wall planes.
//! A cubemap is drawn from one point. The reflection on a door several metres
//! away should meet the same wall at a different point. Keep the finite span
//! and roof line so that gaps and sky retain their unprojected directions.
use glam::Vec2;
use sop_world::building_close::Source;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Street {
    // Unit normal x,z facing into the street, distance from the cube, roof height.
    pub walls: [[f32; 4]; 2],
    // Tangential lower/upper limits, local to the same cube.
    pub limits: [f32; 4],
}

#[derive(Clone, Copy)]
struct Plane {
    data: [f32; 4],
    span: [f32; 2],
    score: f32,
}

impl Plane {
    fn from_bounds(at: [f32; 3], [lo, hi]: [[f32; 3]; 2], normal: [f32; 3]) -> Option<Self> {
        let [x, y, z] = at;
        if lo[0] > x + 32.
            || hi[0] < x - 32.
            || lo[2] > z + 32.
            || hi[2] < z - 32.
            || hi[1] < y + 1.
            || lo[1] > y + 1.
        {
            return None;
        }
        let n = Vec2::new(normal[0], normal[2]).try_normalize()?;
        let a = Vec2::new(lo[0] - x, lo[2] - z);
        let b = Vec2::new(hi[0] - x, hi[2] - z);
        let centre = (a + b) * 0.5;
        let depth = -centre.dot(n);
        let along = centre.dot(n.perp());
        let half = (b - a).length() * 0.5;
        let past = (along.abs() - half).max(0.);
        if !(0.4..=32.).contains(&depth) || half < 1.5 || past > 5. {
            return None;
        }
        Some(Self {
            data: [n.x, n.y, depth, hi[1] - y],
            span: [along - half, along + half],
            score: depth + 2. * past,
        })
    }

    fn direction(self) -> Vec2 {
        Vec2::new(self.data[0], self.data[1])
    }
}

impl Street {
    pub(super) fn gather<'a>(eye: [f64; 3], sources: impl Iterator<Item = &'a Source>) -> Self {
        let at = eye.map(|v| v as f32);
        Self::choose(
            sources
                .flat_map(|s| &s.walls)
                .filter_map(|w| Plane::from_bounds(at, w.bounds, w.normal)),
        )
    }

    fn choose(planes: impl Iterator<Item = Plane>) -> Self {
        // Retain one per orientation. That prevents two neighbouring sections
        // of a long wall from displacing the opposite side of the street.
        let mut sides = [None::<Plane>; 4];
        for p in planes {
            let n = p.direction();
            let index = if n.x.abs() >= n.y.abs() {
                usize::from(n.x < 0.)
            } else {
                2 + usize::from(n.y < 0.)
            };
            if sides[index].is_none_or(|old| p.score < old.score) {
                sides[index] = Some(p);
            }
        }
        let mut result = Self::default();
        let closest = |a: &Plane, b: &Plane| a.score.total_cmp(&b.score);
        if let Some(first) = sides.into_iter().flatten().min_by(closest) {
            result.walls[0] = first.data;
            result.limits[..2].copy_from_slice(&first.span);
            if let Some(other) = sides
                .into_iter()
                .flatten()
                .filter(|p| p.direction().dot(first.direction()) < -0.75)
                .min_by(closest)
            {
                result.walls[1] = other.data;
                result.limits[2..].copy_from_slice(&other.span);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn street_projection_uses_two_distinct_wall_sides_at_the_cube_origin() {
        let at = [2100., 223., -1250.];
        let wall = |x: f32, z: f32, n: f32| {
            Plane::from_bounds(at, [[x, 221., z - 8.], [x, 239., z + 8.]], [n, 0., 0.])
        };
        let left = wall(2098., -1250., 1.).unwrap();
        let right = wall(2114., -1248., -1.).unwrap();
        let duplicate = wall(2098., -1240., 1.).unwrap();
        let street = Street::choose([duplicate, right, left].into_iter());
        assert_eq!(street.walls, [[1., 0., 2., 16.], [-1., 0., 14., 16.]]);
        assert_eq!(street.limits, [-8., 8., -10., 6.]);
        assert!(wall(2080., -1250., -1.).is_none());
        assert!(wall(2098., -1190., 1.).is_none());
        assert!(wall(2098., -1250., 0.).is_none());
        assert_eq!(Street::choose(std::iter::empty()), Street::default());
    }

    #[test]
    fn oblique_wall_uses_actual_length_and_signed_distance() {
        let plane = Plane::from_bounds(
            [0., 2., 0.],
            [[-10., 0., 0.], [0., 12., 10.]],
            [1., 0., -1.],
        )
        .unwrap();
        let metres = 50f32.sqrt();
        assert!((plane.data[2] - metres).abs() < 0.001);
        assert!((plane.span[0] + metres).abs() < 0.001);
        assert!((plane.span[1] - metres).abs() < 0.001);
    }
}
