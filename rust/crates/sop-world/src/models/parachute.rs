//! Source parachute.ts: seven cells, flat triangle normals and four cords.
use crate::Vertex;
use glam::DVec3;
pub struct Parachute {
    pub wing: Vec<Vertex>,
    pub cords: Vec<Vertex>,
}
fn point(across: f64, along: f64, puff: f64) -> [f32; 3] {
    [
        (along + 0.3 * across * across) as f32,
        (3.9 - 0.8 * across * across + puff) as f32,
        (across * 2.5) as f32,
    ]
}
fn vertex(position: [f32; 3], normal: [f32; 3], color: [f32; 3]) -> Vertex {
    Vertex {
        position,
        normal,
        color,
        uv: [0.; 2],
    }
}
impl Default for Parachute {
    fn default() -> Self {
        Self::new()
    }
}
impl Parachute {
    /// Readiness work. The resulting two nonindexed buffers stay resident.
    pub fn new() -> Self {
        let mut wing = Vec::with_capacity(84);
        for cell in 0..7 {
            let rgb = if cell == 3 {
                [255, 240, 212]
            } else if cell % 2 == 1 {
                [232, 83, 41]
            } else {
                [255, 138, 62]
            };
            let color = rgb.map(crate::linear);
            for half in 0..2 {
                let left = (cell as f64 + half as f64 / 2.) * 2. / 7. - 1.;
                let right = left + 1. / 7.;
                let a = point(left, -1., half as f64 * 0.24);
                let b = point(left, 1., half as f64 * 0.24);
                let c = point(right, 1., (1 - half) as f64 * 0.24);
                let d = point(right, -1., (1 - half) as f64 * 0.24);
                for triangle in [[a, b, c], [a, c, d]] {
                    let [a, b, c] = triangle.map(|p| DVec3::from_array(p.map(f64::from)));
                    let normal = (b - a).cross(c - a).normalize().as_vec3().to_array();
                    wing.extend(triangle.map(|p| vertex(p, normal, color)));
                }
            }
        }
        let mut cords = Vec::with_capacity(8);
        let color = [72, 69, 68].map(crate::linear);
        for side in [-1., 1.] {
            for end in [-1., 1.] {
                cords.push(vertex([0., 1.2, (side * 0.2) as f32], [0.; 3], color));
                cords.push(vertex(point(side, end, 0.), [0.; 3], color));
            }
        }
        Self { wing, cords }
    }
}
