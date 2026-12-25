//! Local diffuse light for the native street cameras. In daylight the open
//! lamp layer is idle, so its first 32 rows can carry a small irradiance map.
use super::Input;
use crate::{Renderer, lighting::SourceLightingSnapshot};
use glam::{Vec2, Vec3};
use sop_world::building_close::{Source, Wall};

const SIZE: usize = 32;
const CELL: f32 = 2.;
const REACH: usize = 10;
const BOUNCE_GAIN: f32 = 0.54;
const GRID: usize = SIZE + 2 * (REACH + 16);
const LUMA: Vec3 = Vec3::new(0.3, 0.59, 0.11);

#[derive(PartialEq)]
pub(crate) struct Key {
    scene: (u32, u64),
    center: Vec2,
    sun: Vec3,
    radiance: Vec3,
}

impl Input {
    pub fn directional_lamps(&mut self) {
        // Only xyz are close shadow slots. The fourth ordinal is reserved.
        self.uniform.selected[3] = 1;
    }
}

impl Renderer {
    pub fn prepare_street_bounce<'a>(
        &mut self,
        input: &mut Input,
        eye: [f64; 3],
        light: &SourceLightingSnapshot,
        scene: (u32, u64),
        facades: impl Iterator<Item = &'a Source>,
    ) {
        let Some(a) = self.shared_atmosphere.as_mut() else {
            return;
        };
        let maps = &mut a.lamps;
        let texture = &maps.textures[2];
        if texture.width() < SIZE as u32
            || light.elevation <= 0.
            || input.uniform.control[1] > 0.005
        {
            return;
        }
        // Snap by whole cells so a rebuild doesn't shift samples as we walk.
        let center = (Vec2::new(eye[0] as f32, eye[2] as f32) / 6.).round() * 6.;
        let direction = Vec3::from_array(light.sun_direction.map(|v| v as f32));
        let intensity = Vec3::from_array(light.sun_radiance.map(|v| v as f32))
            * (1. - 0.5 * light.cloud[2] as f32);
        let key = Key {
            scene,
            center,
            sun: (direction * 128.).round().normalize_or_zero(),
            radiance: (intensity * 32.).round() / 32.,
        };
        if !key.center.is_finite() || key.sun.y <= 0. || !key.radiance.is_finite() {
            return;
        }
        if maps.bounce.as_ref() != Some(&key) {
            let mut cells = vec![Cell::default(); GRID * GRID];
            for wall in facades.flat_map(|s| &s.walls) {
                raster(&mut cells, center, wall);
            }
            illuminate(&mut cells, key.sun);
            let pixels = probes(&cells, key.radiance);
            let data = bytemuck::cast_slice(&pixels);
            self.queue.write_texture(
                texture.as_image_copy(),
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE as u32 * 8),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: SIZE as u32,
                    height: SIZE as u32,
                    depth_or_array_layers: 1,
                },
            );
            maps.bounce = Some(key);
            self.record_upload(data.len() as u64, 1);
        }
        // Close shadows use roi only at night. Keep roi.w disabled.
        input.uniform.roi = [center.x, center.y, 0., 0.];
        input.uniform.selected[3] = 2;
    }
}

#[derive(Clone, Copy, Default)]
struct Cell {
    base: f32,
    top: f32,
    normal: Vec2,
    color: Vec3,
}

fn index(x: i32, z: i32) -> Option<usize> {
    if (0..GRID as i32).contains(&x) && (0..GRID as i32).contains(&z) {
        Some(z as usize * GRID + x as usize)
    } else {
        None
    }
}

fn raster(cells: &mut [Cell], center: Vec2, wall: &Wall) {
    let [lo, hi] = wall.bounds;
    let min = Vec2::new(lo[0], lo[2]) - center;
    let max = Vec2::new(hi[0], hi[2]) - center;
    let radius = CELL * GRID as f32 * 0.5;
    if min.max_element() > radius || max.min_element() < -radius || hi[1] <= lo[1] {
        return;
    }
    let Some(v) = wall.input.first() else { return };
    let normal = Vec2::new(wall.normal[0], wall.normal[2]).normalize_or_zero();
    let color = Vec3::from_array(v.vertex.color).clamp(Vec3::ZERO, Vec3::ONE);
    // Pick the bounding-box diagonal tangent to the facade.
    let (a, b) = if normal.x * normal.y > 0. {
        (Vec2::new(min.x, max.y), Vec2::new(max.x, min.y))
    } else {
        (min, max)
    };
    let steps = ((b - a).abs().max_element().ceil() as usize).clamp(1, 4 * GRID);
    for i in 0..=steps {
        let p = (a.lerp(b, i as f32 / steps as f32) + radius) / CELL;
        let Some(j) = index(p.x.floor() as i32, p.y.floor() as i32) else {
            continue;
        };
        if cells[j].top <= cells[j].base || cells[j].top < hi[1] {
            cells[j] = Cell {
                base: lo[1],
                top: hi[1],
                normal,
                color,
            };
        }
    }
}

// Project the silhouette of each intervening building back onto the reflector.
fn illuminate(cells: &mut [Cell], sun: Vec3) {
    let horizontal = Vec2::new(sun.x, sun.z);
    let step = horizontal.normalize_or_zero();
    let rise = CELL * sun.y / horizontal.length().max(0.001);
    for j in 0..cells.len() {
        let c = cells[j];
        if c.top <= c.base {
            continue;
        }
        let facing = c.normal.dot(horizontal).max(0.);
        let mut shade = c.base;
        if facing > 0. {
            for k in 2..=16 {
                let d = step * k as f32;
                let Some(i) = index(
                    (j % GRID) as i32 + d.x.round() as i32,
                    (j / GRID) as i32 + d.y.round() as i32,
                ) else {
                    break;
                };
                let blocker = cells[i];
                if blocker.top > blocker.base {
                    shade = shade.max(blocker.top - rise * k as f32);
                }
            }
        }
        let lit = (c.top - shade).max(0.) / (c.top - c.base).max(3.);
        cells[j].color *= facing * lit;
    }
}

// Integrate only the first wall in each direction. Dark walls still occlude.
// A luminance-weighted ground elevation in alpha follows sloping streets.
fn probes(cells: &[Cell], radiance: Vec3) -> Vec<[u16; 4]> {
    const RAYS: usize = 12;
    let rays: [[i32; REACH]; RAYS] = std::array::from_fn(|r| {
        let dir = Vec2::from_angle(std::f32::consts::TAU * r as f32 / RAYS as f32);
        std::array::from_fn(|k| {
            let d = dir * (k + 1) as f32;
            d.y.round() as i32 * GRID as i32 + d.x.round() as i32
        })
    });
    let mut pixels = Vec::with_capacity(SIZE * SIZE);
    let pad = (GRID - SIZE) / 2;
    for z in pad..pad + SIZE {
        for x in pad..pad + SIZE {
            let mut rgb = Vec3::ZERO;
            let mut ground = 0.;
            for ray in &rays {
                for (k, offset) in ray.iter().enumerate() {
                    let c = cells[((z * GRID + x) as i32 + offset) as usize];
                    if c.top <= c.base {
                        continue;
                    }
                    let weight = (1. - k as f32 / REACH as f32) * BOUNCE_GAIN / RAYS as f32;
                    let light = c.color * radiance * weight;
                    rgb += light;
                    ground += c.base * light.dot(LUMA);
                    break;
                }
            }
            pixels.push([rgb.x, rgb.y, rgb.z, ground].map(|v| half::f16::from_f32(v).to_bits()));
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plaster() -> Cell {
        Cell {
            base: 120.,
            top: 130.,
            normal: Vec2::X,
            color: Vec3::new(0.8, 0.4, 0.2),
        }
    }

    #[test]
    fn facing_and_occlusion_limit_reflected_sun() {
        let mut cells = vec![Cell::default(); GRID * GRID];
        let i = GRID * (GRID / 2) + GRID / 2;
        cells[i] = plaster();
        cells[i + 3] = Cell {
            normal: -Vec2::X,
            ..plaster()
        };
        // A 45 degree sun clears six metres of the ten-metre reflector.
        let sun = Vec3::new(1., 1., 0.).normalize();
        illuminate(&mut cells, sun);
        assert!(
            cells[i]
                .color
                .abs_diff_eq(plaster().color * sun.x * 0.6, 1e-5)
        );
        assert_eq!(cells[i + 3].color, Vec3::ZERO);
        cells[i] = plaster();
        cells[i + 3].top = 150.;
        illuminate(&mut cells, sun);
        assert_eq!(cells[i].color, Vec3::ZERO);
    }

    #[test]
    fn nearest_surface_preserves_hue_and_elevation_and_blocks_far_wall() {
        let mut cells = vec![Cell::default(); GRID * GRID];
        let i = GRID * (GRID / 2) + GRID / 2;
        let center = |grid: &[Cell]| {
            probes(grid, Vec3::ONE)[SIZE * (SIZE / 2) + SIZE / 2]
                .map(|v| half::f16::from_bits(v).to_f32())
        };
        assert_eq!(center(&cells), [0.; 4]);
        cells[i + 5] = plaster();
        let [r, g, b, a] = center(&cells);
        assert!(r > 0. && r == 2. * g && g == 2. * b);
        assert!((a / Vec3::new(r, g, b).dot(LUMA) - 120.).abs() < 0.15);
        cells[i + 3] = Cell {
            color: Vec3::ZERO,
            ..plaster()
        };
        assert_eq!(center(&cells), [0.; 4]);
    }
}
