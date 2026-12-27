//! Local diffuse light for the native street cameras. In daylight the open
//! lamp layer is idle, so its top left corner can carry a small irradiance map.
use super::Input;
use crate::{Renderer, lighting::SourceLightingSnapshot};
use glam::{Vec2, Vec3};
use sop_world::building_close::{Source, Wall};
mod refresh;
mod volume;
pub(crate) use refresh::Cache;

const SIZE: usize = 32;
const CELL: f32 = 2.;
const REACH: usize = 10;
const BOUNCE_GAIN: f32 = 0.54;
const GRID: usize = SIZE + 2 * (REACH + 16);
const LUMA: Vec3 = Vec3::new(0.3, 0.59, 0.11);

#[derive(Clone, Copy, PartialEq)]
struct Key {
    // The simple map and probe atlas share a texture, even at floor zero.
    probe_gi: bool,
    floor: f32,
    scene: (u32, u64),
    center: Vec2,
    sun: Vec3,
    radiance: Vec3,
}

impl Key {
    fn new(
        eye: [f64; 3],
        scene: (u32, u64),
        direction: Vec3,
        intensity: Vec3,
        probe_gi: bool,
    ) -> Self {
        // Snap by whole cells so a rebuild doesn't shift samples as we walk.
        let center = (Vec2::new(eye[0] as f32, eye[2] as f32) / 6.).round() * 6.;
        Self {
            probe_gi,
            floor: if probe_gi {
                (eye[1] as f32 / 4.).round() * 4.
            } else {
                0.
            },
            scene,
            center,
            sun: (direction * 128.).round().normalize_or_zero(),
            radiance: (intensity * 32.).round() / 32.,
        }
    }

    fn apply(&self, input: &mut Input) {
        // Close shadows use roi only at night. Keep roi.w disabled.
        input.uniform.roi = [self.center.x, self.center.y, self.floor, 0.];
        input.uniform.selected[3] = if self.probe_gi { 3 } else { 2 };
    }
}

impl Input {
    /// Only xyz name close shadow slots. Day uses 2 (single map) or 3 (volume).
    /// At night bit 0 enables directionality and bit 2 enables pavement bounce.
    pub fn night_lighting(&mut self, directional: bool, bounce: bool) {
        self.uniform.selected[3] = i32::from(directional) | (i32::from(bounce) << 2);
    }

    pub fn indirect_active(&self) -> bool {
        matches!(self.uniform.selected[3], 3..=5 | 12..=13 | 28..=29 | 60..=61)
    }
}

impl Renderer {
    pub fn street_indirect_active(&self) -> bool {
        self.shared_atmosphere.as_ref().is_some_and(|shared| {
            shared.lamps.submitted_indirect.load(std::sync::atomic::Ordering::Relaxed)
        })
    }

    pub fn prepare_street_bounce<'a>(
        &mut self,
        input: &mut Input,
        eye: [f64; 3],
        light: &SourceLightingSnapshot,
        scene: (u32, u64),
        probe_gi: bool,
        facades: impl Iterator<Item = &'a Source>,
        submit: impl FnOnce(Box<dyn FnOnce() + Send>),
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
        let direction = Vec3::from_array(light.sun_direction.map(|v| v as f32));
        let intensity = Vec3::from_array(light.sun_radiance.map(|v| v as f32))
            * (1. - 0.5 * light.cloud[2] as f32);
        let gi = probe_gi
            && texture.width() >= volume::WIDTH as u32
            && texture.height() >= volume::HEIGHT as u32;
        let key = Key::new(eye, scene, direction, intensity, gi);
        if !key.center.is_finite() || key.sun.y <= 0. || !key.radiance.is_finite() {
            return;
        }
        if maps.bounce.as_ref().is_some_and(|cache| cache.key == key) {
            key.apply(input);
            return;
        }
        let rasterize = || {
            let mut cells = vec![Cell::default(); GRID * GRID];
            for wall in facades.flat_map(|s| &s.walls) {
                raster(&mut cells, key.center, wall);
            }
            cells
        };
        let (width, height, pixels) = if gi {
            let pixels = if let Some(cache) = maps.bounce.as_mut().filter(|c| c.can_cover(&key)) {
                let Some(pixels) = cache.update(key, rasterize, submit) else {
                    cache.key.apply(input);
                    return;
                };
                pixels
            } else {
                refresh::gather(&rasterize(), &key)
            };
            (volume::WIDTH, volume::HEIGHT, pixels)
        } else {
            let mut cells = rasterize();
            illuminate(&mut cells, key.sun);
            (SIZE, SIZE, probes(&cells, key.radiance))
        };
        let data = bytemuck::cast_slice(&pixels);
        self.queue.write_texture(
            texture.as_image_copy(),
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width as u32 * 8),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: width as u32,
                height: height as u32,
                depth_or_array_layers: 1,
            },
        );
        key.apply(input);
        maps.bounce = Some(Cache::new(key));
        self.record_upload(data.len() as u64, 1);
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

    #[test]
    fn stationary_probe_gi_switch_changes_cache_and_shader_even_at_floor_zero() {
        let eye = [12., 1.7, -24.];
        let key = |gi| Key::new(eye, (1, 2), Vec3::Y, Vec3::ONE, gi);
        let mut input = Input::from_source([0.; 2], 80., None, 0., 0., 0., true).unwrap();
        let mut cached = key(false);
        for (gi, rebuild, mode) in [(true, true, 3), (true, false, 3), (false, true, 2)] {
            let next = key(gi);
            assert_eq!(next != cached, rebuild);
            next.apply(&mut input);
            assert_eq!(input.uniform.selected[3], mode);
            assert_eq!(input.uniform.roi, [12., -24., 0., 0.]);
            cached = next;
        }
    }

    #[test]
    fn night_bounce_is_independent_of_directional_light_and_close_shadows() {
        let mut input = Input::from_source([0.; 2], 80., None, 0., 1., 0., true).unwrap();
        input.uniform.selected = [1, 21, 33, -1];
        for (lamps, gi, mode) in [
            (true, true, 5),
            (false, true, 4),
            (true, false, 1),
            (false, false, 0),
        ] {
            input.night_lighting(lamps, gi);
            assert_eq!(input.uniform.selected, [1, 21, 33, mode]);
            assert_eq!(input.indirect_active(), gi);
        }
    }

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
