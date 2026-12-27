//! Small driver-only desk. Geometry is local to the existing driver eye:
//! +X forward, +Y up, +Z right. Moving parts have their own rigid pivots.
use glam::{Vec3, vec3};
use sop_world::models::tram_service::Vertex;

pub const DESK: usize = 80;
pub const LEVER: usize = DESK + 1;
pub const NEEDLE: usize = DESK + 2;
pub const DIAL: [f64; 3] = [0.735, -0.306, 0.];
pub const PIVOT: [f64; 3] = [0.53, -0.434, -0.32];
const BLOCKS: [usize; 3] = [6 + 17 + 12 + 8, 4, 2];
pub(super) const VERTICES: usize = (BLOCKS[0] + BLOCKS[1] + BLOCKS[2]) * 36;

pub(super) fn range(draw: usize, first: u32) -> (u32, u32) {
    let n = draw - DESK;
    (
        first + BLOCKS[..n].iter().sum::<usize>() as u32 * 36,
        BLOCKS[n] as u32 * 36,
    )
}

pub(super) fn fill(vertices: &mut [Vertex]) {
    let mut cursor = 0;
    let mut block = |centre: Vec3, size: Vec3, colour: [f32; 3], angle: f32| {
        let rotation = glam::Quat::from_rotation_x(angle);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        for i in 0..3 {
            for sign in [-1., 1.] {
                let n = sign * axes[i];
                let u = axes[(i + 1) % 3];
                let v = sign * axes[(i + 2) % 3];
                for corner in [-u - v, u - v, u + v, -u - v, u + v, -u + v] {
                    vertices[cursor] = Vertex {
                        position: (centre + rotation * ((n + corner) * size * 0.5)).to_array(),
                        normal: (rotation * n).to_array(),
                        colour,
                        opening: [0.; 3],
                        glow: 0.,
                        uv: [0.; 2],
                    };
                    cursor += 1;
                }
            }
        }
    };
    let shell = [0.076, 0.10, 0.125];
    let rubber = [0.014, 0.021, 0.028];
    let ice = [0.64, 0.87, 0.93];
    let amber = [1., 0.38, 0.035];
    let dial = Vec3::from_array(DIAL.map(|v| v as f32));
    block(vec3(0.76, -0.53, 0.12), vec3(0.62, 0.19, 1.3), shell, 0.);
    block(vec3(0.82, -0.335, 0.), vec3(0.13, 0.27, 0.31), rubber, 0.);
    block(
        vec3(0.748, -0.315, 0.),
        vec3(0.014, 0.208, 0.27),
        [0.012, 0.04, 0.053],
        0.,
    );
    block(vec3(0.81, -0.198, 0.), vec3(0.19, 0.014, 0.33), shell, 0.);
    block(vec3(0.79, -0.39, 0.32), vec3(0.18, 0.12, 0.275), rubber, 0.);
    block(
        vec3(0.688, -0.396, 0.32),
        vec3(0.026, 0.094, 0.25),
        shell,
        0.,
    );
    // 0..80 km/h in 5 km/h divisions, major ticks every 10.
    for i in 0..=16 {
        let angle = (i as f32 - 8.) * 0.27;
        let major = i % 2 == 0;
        block(
            dial + glam::Quat::from_rotation_x(angle) * Vec3::Y * 0.085,
            vec3(0.005, if major { 0.016 } else { 0.008 }, 0.004),
            if i >= 14 { amber } else { ice },
            angle,
        );
    }
    for i in 0..6 {
        let z = 0.225 + 0.038 * i as f32;
        block(vec3(0.67, -0.392, z), vec3(0.018, 0.036, 0.033), rubber, 0.);
        block(
            vec3(0.658, -0.392, z),
            vec3(0.009, 0.026, 0.023),
            if i < 2 { amber } else { ice },
            0.,
        );
    }
    for i in 0..4 {
        let z = -0.15 + 0.1 * i as f32;
        block(vec3(0.58, -0.43, z), vec3(0.07, 0.02, 0.075), rubber, 0.);
        block(
            vec3(0.58, -0.412, z),
            vec3(0.055, 0.021, 0.056),
            if i == 3 { [0.85, 0.03, 0.02] } else { shell },
            0.,
        );
    }
    block(vec3(0., 0.085, 0.), vec3(0.027, 0.17, 0.028), shell, 0.);
    block(vec3(0., 0.168, 0.), vec3(0.06, 0.055, 0.138), rubber, 0.);
    block(vec3(0., 0.2, 0.), vec3(0.046, 0.01, 0.113), shell, 0.);
    block(vec3(0., 0.17, 0.073), vec3(0.025, 0.027, 0.01), amber, 0.);
    block(
        vec3(-0.006, 0.038, 0.),
        vec3(0.005, 0.076, 0.005),
        amber,
        0.,
    );
    block(vec3(-0.012, 0., 0.), Vec3::splat(0.014), ice, 0.);
    assert_eq!(cursor, VERTICES);
}
