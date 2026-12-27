//! Experimental one-metre emissive voxels for the native street camera.
//! Level zero remains the lamp pass. Level one is a separate, cached atlas.
use super::Input;
use crate::{Renderer, lighting::SourceLightingSnapshot};
use glam::Vec3;
use sop_world::{building_close::Complete, facade_route::FacadeFamily as F};
use std::hash::{DefaultHasher, Hash, Hasher};

const N: usize = 32;
const H: usize = 16;
const PLANE: usize = N * N;
const SIDE: usize = N * 4;

// Layer two is a quarter of the lamp map. Its first mip must fit the
// entire atlas, including cached spill and the shadow resolve alongside it.
const ATLAS: u32 = SIDE as u32 * 2;
fn fits(size: u32) -> bool {
    size / 8 >= ATLAS
}

pub(crate) fn levels(layer: usize, size: u32) -> u32 {
    1 + u32::from(
        layer == 2
            && fits(size)
            && cfg!(not(target_arch = "wasm32"))
            && crate::graphics_mode::feature("SOP_EMISSIVE_VOXELS"),
    )
}

// Reserve the lazy depth target and camera before a window enters view.
pub(crate) fn lighting_reserve(size: u32) -> u64 {
    if levels(2, size) == 1 {
        return 0;
    }
    let side = u64::from(size / 8);
    let shadows = std::env::var("SOP_WINDOW_SPILL").as_deref() != Ok("0")
        && std::env::var("SOP_WINDOW_SHADOWS").as_deref() != Ok("0");
    side * side * 8 + if shadows { crate::source_scene::window_shadow::GPU_BYTES } else { 0 }
}

#[derive(PartialEq)]
pub(crate) struct Key {
    origin: Vec3,
    epoch: u32,
    walls: u64,
    hour: u32,
    windows: u32,
}

#[derive(Default, Clone, Copy)]
struct Cell {
    solid: bool,
    source: Vec3,
}

fn index(p: Vec3) -> Option<usize> {
    let [x, y, z] = p.floor().as_ivec3().to_array().map(|i| i as usize);
    if x < N && z < N && y < H {
        Some(y * PLANE + z * N + x)
    } else {
        None
    }
}

fn open(code: u32, hour: u32) -> bool {
    (if hour < 6 { hour + 24 } else { hour }) <= code % 32
}

// Match native_windows.wgsl's bay/row test at the centre of a pane.
// CPU and GPU sine rounding can disagree near the threshold.
fn occupied([x, y, width, style]: [f32; 4], windows: f32) -> bool {
    let w = width.rem_euclid(1024.);
    let i = style.floor() as usize;
    if i >= 5 || w < 0.1 {
        return false;
    }
    let seed = (style.fract() * 32768.).floor();
    let pitch = if seed % 16. >= 13. {
        3.8
    } else {
        [2.9, 3.1, 2.6, 3.6, 2.8][i]
    };
    let ground = [4.4, 4., 3.6, 2.9, 3.][i];
    let h = [3.7, 3.4, 3.1, 2.85, 2.9][i]
        * (0.8 + (style.fract() * 1024.).floor() % 32. * (0.45 / 31.));
    let a = (x / w * (w / pitch).round()).floor() + (seed + 0.5) / 32768. * 97.;
    let b = ((y - ground) / h).floor();
    ((a * 127.1 + b * 311.7).sin() * 43758.5453).rem_euclid(1.)
        <= windows * if y < ground { 1.6 } else { 1. }
}

#[derive(Default)]
struct Sources {
    window: Option<crate::source_scene::window_shadow::View>,
    glass: usize,
    pavement: Vec<[f32; 4]>,
    shops: usize,
    panes: usize,
    // Visible kit geometry in the neighbourhood, ordered by trade.
    goods: [usize; 3],
    open_rooms: [usize; 3],
}

// Quarter-metre receivers in the same footprint as the voxel volume.
// Integrate each luminous triangle with three equal-weight samples. Each
// contributes projected solid angle times the pavement's incidence cosine.
fn pane(map: &mut [[f32; 4]], [a, b, c]: [Vec3; 3], outward: Vec3, floor: f32, lit: bool) {
    let cross = (b - a).cross(c - a);
    let area = cross.length() * 0.5;
    if area < 1e-6 {
        return;
    }
    let mut n = cross.normalize();
    if n.dot(outward) < 0. {
        n = -n;
    }
    let mid = (a + b + c) / 3.;
    let samples = [a, b, c].map(|p| mid.lerp(p, 0.5));
    let lo = (a.min(b).min(c) - 5.) * 4.;
    let hi = (a.max(b).max(c) + 5.) * 4.;
    let tangent = Vec3::Y.cross(outward).normalize_or_zero();
    let [u, v, w] = [a, b, c].map(|p| p.dot(tangent));
    for z in lo.z as usize..(hi.z.ceil() as usize).min(SIDE) {
        for x in lo.x as usize..(hi.x.ceil() as usize).min(SIDE) {
            let p = Vec3::new((x as f32 + 0.5) * 0.25, floor, (z as f32 + 0.5) * 0.25);
            let depth = (p - mid).dot(outward);
            if !(-0.6..5.).contains(&depth) {
                continue;
            }
            let texel = &mut map[z * SIDE + x];
            // Suppress the old decal across the jambs, even after closing.
            let along = p.dot(tangent);
            let gap = (along - along.clamp(u.min(v).min(w), u.max(v).max(w))).abs();
            if depth < 3. && gap < 1. {
                texel[1] = texel[1].max(((1. - gap) * 4.).clamp(0., 1.));
            }
            if !lit || depth <= 0. {
                continue;
            }
            for s in samples {
                let d = p - s;
                let r2 = d.length_squared();
                let fade = ((25. - r2) / 16.).clamp(0., 1.);
                let flux = area / 3. * d.dot(n).max(0.) * (-d.y).max(0.) * fade * fade
                    / (r2 + 0.12).powi(2);
                texel[0] += flux;
                texel[2] += flux * floor;
            }
        }
    }
}

fn raster(grid: &mut [Cell], key: &Key, wall: &Complete, counts: &mut Sources) {
    let Some(face) = wall
        .primary
        .source
        .walls
        .iter()
        .find(|f| f.id == wall.primary.key.wall)
    else {
        return;
    };
    let [lo, hi] = face.bounds.map(|p| Vec3::from(p) - key.origin);
    if hi.min_element() < 0. || lo.x >= N as f32 || lo.z >= N as f32 || lo.y >= H as f32 {
        return;
    }
    let normal = Vec3::from(face.normal).normalize_or_zero();
    let mut a = lo;
    let mut b = hi;
    if normal.x * normal.z > 0. {
        std::mem::swap(&mut a.x, &mut b.x);
    }
    let steps = (((hi - lo).max_element() * 3.).ceil() as usize).clamp(1, 1024);
    for s in 0..=steps {
        let p = a.lerp(b, s as f32 / steps as f32);
        for y in (lo.y.floor() as usize)..(hi.y.ceil() as usize).min(H) {
            if let Some(j) = index(Vec3::new(p.x, y as f32, p.z)) {
                grid[j].solid = true;
            }
        }
    }
    let mut moment = Vec3::ZERO;
    let mut floor_sum = 0.;
    let mut total = 0.;
    for c in &wall.chunks {
        if matches!(c.family, F::ShopSign) {
            for t in c.geometry.indices.chunks_exact(3) {
                let i = t[0] as usize;
                let id = (c.geometry.attributes[i].detail[0] + 0.002).floor() as u32;
                let trade = match id {
                    2019 => 0,
                    2021 => 1,
                    2022 => 2,
                    _ => continue,
                };
                if index(Vec3::from(c.geometry.vertices[i].position) - key.origin).is_some() {
                    counts.goods[trade] += 1;
                }
            }
        }
        if !matches!(c.family, F::Display | F::Finish) {
            continue;
        }
        let g = &c.geometry;
        for t in g.indices.chunks_exact(3) {
            let ids = [t[0], t[1], t[2]].map(|v| v as usize);
            let d = g.attributes[ids[0]].detail;
            if matches!(c.family, F::Display)
                && (2030.0..2031.0).contains(&(d[0] + 0.002))
                && !counts.pavement.is_empty()
            {
                let points = ids.map(|i| Vec3::from(g.vertices[i].position) - key.origin);
                let floor = points[0].y - g.attributes[ids[0]].facade[1];
                let code = ((d[0] + 0.002).fract() * 100.) as u32;
                if open(code, key.hour) {
                    let [a, b, c] = points;
                    let area = (b - a).cross(c - a).length() * 0.5;
                    moment += (a + b + c) * (area / 3.);
                    floor_sum += floor * area;
                    total += area;
                }
                pane(
                    &mut counts.pavement,
                    points,
                    normal,
                    floor,
                    open(code, key.hour),
                );
                counts.glass += 1;
            }
            let source = match c.family {
                F::Display => {
                    // Modelled glass encodes closing time after the decimal.
                    // Printed displays pack the shop slot above the low six bits.
                    let slot = (d[3].round() as u32) / 64;
                    if d[0] >= 1999.5 {
                        if d[0] < 2999.5 || !open(((d[0] + 0.002).fract() * 100.) as u32, key.hour)
                        {
                            continue;
                        }
                        match (d[0] + 0.002).floor() as u32 {
                            3012..=3014 => counts.open_rooms[0] += 1,
                            3019 => counts.open_rooms[1] += 1,
                            3023 => counts.open_rooms[2] += 1,
                            _ => {}
                        }
                    } else if slot > 0 && !open(slot - 1, key.hour) {
                        continue;
                    }
                    counts.shops += 1;
                    Vec3::new(0.45, 0.28, 0.14)
                }
                F::Finish if d[0] >= 299.5 && matches!(d[2] as i32, 7 | 16) => {
                    let f = ids.map(|i| g.attributes[i].facade);
                    let mid = std::array::from_fn(|j| (f[0][j] + f[1][j] + f[2][j]) / 3.);
                    if !occupied(mid, key.windows as f32 / 64.) {
                        continue;
                    }
                    counts.panes += 1;
                    Vec3::new(0.15, 0.085, 0.039)
                }
                _ => continue,
            };
            let [p, q, r] = ids.map(|i| Vec3::from(g.vertices[i].position) - key.origin);
            let steps = ((p.distance(q).max(p.distance(r)).max(q.distance(r)) * 2.).ceil()
                as usize)
                .clamp(1, 48);
            let area = (q - p).cross(r - p).length() * 0.5;
            let energy = source * (area * 2. / ((steps + 1) * (steps + 2)) as f32);
            for u in 0..=steps {
                for v in 0..=steps - u {
                    let pos = p + ((q - p) * u as f32 + (r - p) * v as f32) / steps as f32;
                    // The kit room is painted 80 cm behind the wall plane.
                    // Inject through its opening on the street side of the blocker.
                    let offset = if matches!(c.family, F::Display) && d[0] >= 2999.5 {
                        1.05
                    } else {
                        0.45
                    };
                    if let Some(j) = index(pos + normal * offset) {
                        grid[j].source = (grid[j].source + energy).min(Vec3::splat(0.75));
                    }
                }
            }
        }
    }
    if total > 0.01 {
        let center = key.origin + Vec3::new(16., 4., 16.);
        let eye = key.origin + moment / total;
        if eye.distance(center) < 9.
            && counts
                .window
                .is_none_or(|v| v.distance() > eye.distance(center))
        {
            counts.window = Some(crate::source_scene::window_shadow::View::new(
                eye,
                normal,
                center,
                key.origin.y + floor_sum / total,
            ));
        }
    }
}

// Six Jacobi steps diffuse radiance through free space. A solid voxel
// contributes its own emission but never transmits incoming light.
fn solve(grid: &[Cell]) -> Vec<Vec3> {
    let mut prev: Vec<_> = grid.iter().map(|c| c.source).collect();
    let mut next = prev.clone();
    for _ in 0..6 {
        for y in 1..H - 1 {
            for z in 1..N - 1 {
                for x in 1..N - 1 {
                    let i = y * PLANE + z * N + x;
                    if !grid[i].solid {
                        let light = prev[i - 1]
                            + prev[i + 1]
                            + prev[i - N]
                            + prev[i + N]
                            + prev[i - PLANE]
                            + prev[i + PLANE];
                        next[i] = grid[i].source + light * (0.91 / 6.);
                    }
                }
            }
        }
        std::mem::swap(&mut prev, &mut next);
    }
    prev
}

impl Renderer {
    pub fn release_window_lighting(&mut self) {
        if let Some(shared) = &mut self.shared_atmosphere {
            shared.lamps.clear_window_lighting();
        }
    }

    pub fn window_lighting_resources(&self) -> (bool, bool) {
        self.shared_atmosphere.as_ref().map_or((false, false), |a| {
            (
                a.lamps.textures[2].mip_level_count() > 1,
                a.lamps.window_shadow.is_some(),
            )
        })
    }

    pub fn prepare_emissive_voxels(
        &mut self,
        input: &mut Input,
        light: &SourceLightingSnapshot,
        epoch: u32,
    ) {
        let Some(a) = self.shared_atmosphere.as_mut() else {
            return;
        };
        let maps = &mut a.lamps;
        let texture = &maps.textures[2];
        if texture.mip_level_count() < 2
            || texture.width() / 2 < ATLAS
            || texture.height() / 2 < ATLAS
        {
            return;
        }
        let f = &mut input.uniform;
        let center = Vec3::new(f.box_xz[0], f.control[0], f.box_xz[1]);
        let origin = (center * 0.25 + Vec3::splat(0.5)).floor() * 4. - Vec3::new(16., 4., 16.);
        let walls = || {
            self.pages
                .values()
                .filter_map(|p| p.close.as_ref())
                .flat_map(|p| p.voxel_walls())
        };
        let mut hash = DefaultHasher::new();
        for w in walls() {
            let k = &w.primary.key;
            k.wall.hash(&mut hash);
            k.generation.hash(&mut hash);
            k.digest.hash(&mut hash);
        }
        let key = Key {
            origin,
            epoch,
            walls: hash.finish(),
            hour: light.hour.ceil() as u32,
            windows: (light.windows * 64.).round() as u32,
        };
        f.selected[3] |= 8;
        let windows = std::env::var("SOP_WINDOW_SPILL").as_deref() != Ok("0");
        if windows {
            f.selected[3] |= 16;
        }
        if maps.emission.as_ref() == Some(&key) {
            if maps.window_view.is_some() {
                f.selected[3] |= 32;
            }
            return;
        }
        let start = std::time::Instant::now();
        let mut grid = vec![Cell::default(); H * PLANE];
        let mut counts = Sources::default();
        if windows {
            counts.pavement.resize(SIDE * SIDE, [0.; 4]);
        }
        for w in walls() {
            raster(&mut grid, &key, &w, &mut counts);
        }
        maps.window_view = counts
            .window
            .filter(|_| std::env::var("SOP_WINDOW_SHADOWS").as_deref() != Ok("0"));
        if maps.window_view.is_some() {
            maps.window_shadow.get_or_insert_with(|| {
                crate::source_scene::window_shadow::Shadow::new(&self.device, &self.camera_layout)
            });
            f.selected[3] |= 32;
        }
        let mut atlas = vec![[0u16; 4]; SIDE * SIDE];
        for (i, v) in solve(&grid).into_iter().enumerate() {
            let y = i / PLANE;
            let j = (y / 4 * N + i / N % N) * SIDE + y % 4 * N + i % N;
            atlas[j] = v
                .extend(0.)
                .to_array()
                .map(|x| half::f16::from_f32(x).to_bits());
        }
        atlas.extend(
            counts
                .pavement
                .iter()
                .map(|p| p.map(|x| half::f16::from_f32(x).to_bits())),
        );
        let rows = atlas.len() / SIDE;
        let mut dst = texture.as_image_copy();
        dst.mip_level = 1;
        self.queue.write_texture(
            dst,
            bytemuck::cast_slice(&atlas),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIDE as u32 * 8),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: SIDE as u32,
                height: rows as u32,
                depth_or_array_layers: 1,
            },
        );
        tracing::info!(
            shops = counts.shops,
            glass_triangles = counts.glass,
            window_shadow = maps.window_view.is_some(),
            pavement_peak = counts.pavement.iter().map(|p| p[0]).fold(0f32, f32::max),
            panes = counts.panes,
            noodle_goods = counts.goods[0],
            book_goods = counts.goods[1],
            pharmacy_goods = counts.goods[2],
            noodle_room = counts.open_rooms[0],
            book_room = counts.open_rooms[1],
            pharmacy_room = counts.open_rooms[2],
            emitters = grid.iter().filter(|v| v.source.x > 0.).count(),
            us = start.elapsed().as_micros() as u64,
            "Emissive voxels updated"
        );
        maps.emission = Some(key);
        self.record_upload((SIDE * rows * 8) as u64, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atlas_fits_only_large_lamp_maps() {
        assert!(fits(2048));
        assert!(!fits(1024));
        assert!(!fits(1));
        assert_eq!(levels(2, 1024), 1);
    }
    #[test]
    fn pane_spill_faces_out_and_respects_closing() {
        let mut map = vec![[0.; 4]; SIDE * SIDE];
        let glass = [
            Vec3::new(15., 4., 16.),
            Vec3::new(17., 4., 16.),
            Vec3::new(16., 6., 16.),
        ];
        let at = |z: usize| z * SIDE + 64;
        pane(&mut map, glass, Vec3::Z, 3., false);
        assert_eq!(map[at(68)][1], 1.);
        assert!(map.iter().all(|p| p[0] == 0.));
        pane(&mut map, glass, Vec3::Z, 3., true);
        assert!(map[at(68)][0] > map[at(77)][0]);
        assert!(map[at(77)][0] > 0.);
        assert_eq!(map[at(60)][0], 0.);
        assert_eq!(map[at(86)][0], 0.);
        assert!((map[at(68)][2] / map[at(68)][0] - 3.).abs() < 1e-5);
        let original = map[at(68)][0];
        pane(&mut map, [glass[2], glass[1], glass[0]], Vec3::Z, 3., true);
        assert!((map[at(68)][0] - 2. * original).abs() < 1e-5);
    }

    #[test]
    fn emissive_wall_blocks_spill() {
        let mut grid = vec![Cell::default(); H * PLANE];
        let i = 8 * PLANE + 16 * N + 15;
        grid[i].source = Vec3::X;
        assert!(solve(&grid)[i + 2].x > 0.);
        for row in grid.chunks_exact_mut(N) {
            row[16].solid = true;
        }
        let light = solve(&grid);
        assert!(light[i - 1].x > 0.);
        assert_eq!(light[i + 2], Vec3::ZERO);
        assert!(open(26, 1) && !open(23, 1) && open(22, 22) && !open(21, 22));
    }
}
