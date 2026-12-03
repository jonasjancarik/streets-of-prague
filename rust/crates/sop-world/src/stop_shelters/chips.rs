//! Source debris.ts glass spill and particles.ts chip motion. Cosmetic only:
//! one bounded pool, caller's existing random stream and simulation clock.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
}
use anyhow::{Result, ensure};
use sop_core::Camera;
use std::mem::size_of;
pub const CAPACITY: usize = 900;
pub const MAX_VERTICES: usize = CAPACITY * 18;
const PALETTE: [[f64; 3]; 3] = [[0.86, 0.92, 0.92], [0.74, 0.84, 0.84], [0.93, 0.96, 0.95]];
struct Chip {
    position: [f64; 3], // Source x,y,z (up), unlike renderer x,z,-y.
    velocity: [f64; 3],
    color: [f64; 3],
    radius: f64,
    age: f64,
    life: f64,
    rotation: f64,
    seed: f64,
    spin: f64,
    fall: f64,
    drag: f64,
    floor: f64,
    lift: f64,
    flat: bool,
}

pub struct Chips {
    chips: Vec<Chip>,
    vertices: Vec<Vertex>,
    emitted: u64,
}
impl Chips {
    pub fn allocation_bytes() -> usize {
        size_of::<Self>() + CAPACITY * size_of::<Chip>() + MAX_VERTICES * size_of::<Vertex>()
    }
    pub fn new() -> Result<Self> {
        let mut chips = Vec::new();
        chips.try_reserve_exact(CAPACITY)?;
        let mut vertices = Vec::new();
        vertices.try_reserve_exact(MAX_VERTICES)?;
        ensure!(
            chips.capacity() == CAPACITY && vertices.capacity() == MAX_VERTICES,
            "chip fixed allocation"
        );
        Ok(Self {
            chips,
            vertices,
            emitted: 0,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.chips.capacity() * size_of::<Chip>()
            + self.vertices.capacity() * size_of::<Vertex>()
    }
    pub fn count(&self) -> usize {
        self.chips.len()
    }
    pub fn clear(&mut self) {
        self.chips.clear();
        self.vertices.clear();
        self.emitted = 0;
    }
    pub fn emitted(&self) -> u64 {
        self.emitted
    }
    /// Full Source count, dropping the oldest cosmetic chip at pool saturation.
    /// Preserve Source's thirteen seeded draws per glass crumb. Source sprite
    /// rotation/seed use unseeded Math.random; native derives those two cosmetic
    /// fields from existing draws so they cannot perturb gameplay randomness.
    pub fn spill(
        &mut self,
        p: [f64; 3],
        velocity: [f64; 2],
        count: u16,
        mut random: impl FnMut() -> f64,
    ) -> Result<()> {
        ensure!(
            p.into_iter().chain(velocity).all(f64::is_finite) && count <= 160,
            "actual glass spill"
        );
        let mut r = || -> Result<f64> {
            let v = random();
            ensure!(
                v.is_finite() && (0. ..1.).contains(&v),
                "chip Source random"
            );
            Ok(v)
        };
        for _ in 0..count {
            let t = r()? * std::f64::consts::TAU;
            let v = 0.3 + r()? * 2.5;
            let keep = 0.2 + r()? * 0.4;
            let color = PALETTE[(r()? * 3.).floor() as usize];
            let tone = 0.8 + r()? * 0.35;
            let lift = 0.004 + r()? * 0.01;
            let chip = Chip {
                position: [
                    p[0] + (r()? - 0.5) * 0.6,
                    p[1] + (r()? - 0.5) * 0.6,
                    p[2] + 0.2 + r()? * 0.6,
                ],
                velocity: [
                    velocity[0] * keep + t.cos() * v,
                    velocity[1] * keep + t.sin() * v,
                    0.5 + r()? * 2.5,
                ],
                radius: 0.008 + r()? * 0.02,
                life: 50. + r()? * 30.,
                color: color.map(|v| v * tone),
                spin: (r()? - 0.5) * 20.,
                rotation: t,
                seed: (keep - 0.2) / 0.4,
                age: 0.,
                fall: 9.8,
                drag: 0.15,
                floor: p[2] + lift,
                lift,
                flat: false,
            };
            if self.chips.len() == CAPACITY {
                self.chips.remove(0);
            }
            self.chips.push(chip);
            self.emitted = self
                .emitted
                .checked_add(1)
                .expect("Source chip count exhausted");
        }
        Ok(())
    }
    pub fn update(&mut self, dt: f64, mut ground: impl FnMut(f64, f64) -> f64) -> Result<()> {
        ensure!(
            dt.is_finite() && (0. ..=0.25).contains(&dt),
            "existing chip presentation step"
        );
        if dt == 0. {
            return Ok(());
        }
        self.chips.retain_mut(|p| {
            p.age += dt;
            if p.age >= p.life {
                return false;
            }
            let k = (-p.drag * dt).exp();
            for v in &mut p.velocity {
                *v *= k;
            }
            p.velocity[2] -= p.fall * dt;
            for i in 0..3 {
                p.position[i] += p.velocity[i] * dt;
            }
            p.rotation += p.spin * dt;
            if p.position[2] < p.floor && p.velocity[2] < 0. {
                let z = ground(p.position[0], p.position[1]);
                // Cosmetic crumbs retain their last real floor if its new tile
                // is unavailable. They never demand/pin collision residency.
                if z.is_finite() {
                    p.floor = z + p.lift;
                }
            }
            if p.position[2] <= p.floor {
                p.position[2] = p.floor;
                if p.velocity[2] < 0. {
                    p.velocity[2] *= -0.25;
                    p.velocity[0] *= 0.55;
                    p.velocity[1] *= 0.55;
                    p.spin *= 0.5;
                    if p.velocity[2] < 0.4 {
                        p.velocity[2] = 0.;
                        p.fall = 0.;
                        p.velocity[0] *= 0.6;
                        p.velocity[1] *= 0.6;
                        p.flat = true;
                        p.spin = 0.;
                        p.drag = 0.;
                    }
                }
                if p.flat {
                    let v = p.velocity[0].hypot(p.velocity[1]);
                    let slow = 6. * dt;
                    let k = if v <= slow { 0. } else { 1. - slow / v };
                    p.velocity[0] *= k;
                    p.velocity[1] *= k;
                }
            }
            true
        });
        Ok(())
    }
    pub fn vertices(&mut self, camera: Camera) -> &[Vertex] {
        self.vertices.clear();
        let forward = glam::DVec3::from_array(camera.target) - glam::DVec3::from_array(camera.eye);
        let right = forward
            .cross(glam::DVec3::from_array(camera.up))
            .normalize_or_zero();
        let up = right.cross(forward.normalize_or_zero()).normalize_or_zero();
        const Q: [[f64; 2]; 8] = [
            [-1., -0.3],
            [-0.3, -1.],
            [0.3, -1.],
            [1., -0.3],
            [1., 0.3],
            [0.3, 1.],
            [-0.3, 1.],
            [-1., 0.3],
        ];
        for p in &self.chips {
            let centre = glam::DVec3::new(p.position[0], p.position[2], -p.position[1]);
            let length = 0.55 + 0.45 * ((p.seed * 7.31) % 1.);
            let aspect = length
                * if p.flat {
                    1.
                } else {
                    0.25 + 0.75 * (p.rotation * 1.7 + p.seed * 6.).cos().abs()
                };
            let (s, c) = p.rotation.sin_cos();
            let radius = p.radius;
            let alpha = ((1. - p.age / p.life) / 0.25).clamp(0., 1.) as f32;
            let polygon = Q.map(|[x, y]| {
                let (x, y) = ((c * x - s * y) * aspect * radius, (s * x + c * y) * radius);
                centre
                    + if p.flat {
                        glam::DVec3::new(x, 0., y)
                    } else {
                        right * x + up * y
                    }
            });
            let normal = if p.flat {
                glam::DVec3::Y
            } else {
                -forward.normalize_or_zero()
            };
            for i in 1..7 {
                for position in [polygon[0], polygon[i], polygon[i + 1]] {
                    self.vertices.push(Vertex {
                        position: position.as_vec3().to_array(),
                        normal: normal.as_vec3().to_array(),
                        color: [
                            p.color[0] as f32,
                            p.color[1] as f32,
                            p.color[2] as f32,
                            alpha,
                        ],
                    });
                }
            }
        }
        &self.vertices
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glass_spill_preserves_game_rng_pause_and_bounded_lifetime() {
        let mut chips = Chips::new().unwrap();
        let mut draws = 0;
        for _ in 0..6 {
            chips
                .spill([-4379.799, 1316.203, 14.36648], [8., 0.], 160, || {
                    draws += 1;
                    0.5
                })
                .unwrap();
        }
        assert_eq!(
            draws,
            6 * 160 * 13,
            "cosmetic fields cannot consume gameplay RNG"
        );
        assert_eq!((chips.count(), chips.emitted()), (900, 960));
        let bytes = chips.retained_bytes();
        assert_eq!(bytes, Chips::allocation_bytes());
        let before = chips.chips[0].position;
        chips
            .update(0., |_, _| panic!("pause does not query/advance ground"))
            .unwrap();
        assert_eq!(chips.chips[0].position, before);
        let camera = Camera {
            eye: [-4380., 16., -1316.],
            target: [-4379., 14., -1316.],
            up: [0., 1., 0.],
            fov: 60.,
            near: 0.1,
        };
        assert_eq!(chips.vertices(camera).len(), MAX_VERTICES);
        assert_eq!(
            chips.chips[0].age, 0.,
            "camera/GPU recovery does not advance chips"
        );
        for _ in 0..3600 {
            chips.update(1. / 60., |_, _| 14.36648).unwrap();
        }
        assert!(
            chips
                .chips
                .iter()
                .all(|p| p.flat && p.position[2] >= 14.36648)
        );
        assert!(
            chips
                .vertices(camera)
                .iter()
                .all(|v| v.color[3] > 0. && v.color[3] < 1.)
        );
        for _ in 0..360 {
            chips.update(1. / 60., |_, _| 14.36648).unwrap();
        }
        assert_eq!(chips.count(), 0);
        assert!(chips.vertices(camera).is_empty());
        assert_eq!(chips.retained_bytes(), bytes);
    }
}
