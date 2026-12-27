//! Native lab bridge. Compiled into sop-render by scripts/solstice-full.mjs.
use crate::{Renderer, diagnostics::DrawStats};
use sol_glam::{Mat4, Vec2, Vec3};
use solstice_asset::{Instance, Light, Material, SceneAsset};
use solstice_builder::{Mesh, Vertex, build_virtual_mesh, paginate};
use solstice_render::{Camera, Environment, Fallbacks, Gpu, Place, TimeOfDay};
use sop_world::{
    Vertex as V,
    facade_route::{FacadeChunk, FacadeFamily as F},
    streaming::Cache,
    tile_job::PreparedTile,
};
use std::{cell::RefCell, collections::BTreeMap, sync::OnceLock, time::Instant};

fn mode() -> &'static str {
    static SWITCH: OnceLock<String> = OnceLock::new();
    SWITCH.get_or_init(|| std::env::var("SOP_FULL").unwrap_or_default())
}
pub(crate) fn enabled() -> bool {
    matches!(
        mode(),
        "lit" | "unlit" | "no-gi" | "clusters" | "voxels" | "diffuse"
    )
}
thread_local! {
    static LIVE:RefCell<Option<Live>>=const{RefCell::new(None)};
    static LAMPS:RefCell<Vec<Light>>=const{RefCell::new(Vec::new())};
    static WAIT:RefCell<Option<Instant>>=const{RefCell::new(None)};
}
// Asset preparation runs on a worker. The render thread consumes its meshes.
static CARS: std::sync::Mutex<Vec<Mesh>> = std::sync::Mutex::new(Vec::new());
pub(crate) fn traffic(bank: &sop_world::models::traffic::PreparedTrafficBodies) {
    if !enabled() {
        return;
    }
    {
        let mut out = CARS.lock().unwrap();
        *out = sop_world::models::traffic::CLASSES
            .iter()
            .map(|&class| {
                let b = bank.get(class).unwrap();
                let part = &b.parts[2];
                Mesh {
                    vertices: b
                        .vertices
                        .iter()
                        .map(|v| Vertex {
                            position: v.position.into(),
                            normal: v.normal.into(),
                            uv: Vec2::ZERO,
                        })
                        .collect(),
                    indices: b.indices[part.start as usize..part.end as usize].to_vec(),
                }
            })
            .collect()
    }
}
pub(crate) fn lamps(rows: impl Iterator<Item = ([f32; 4], [f32; 4], [f32; 4])>) {
    if !enabled() {
        return;
    }
    LAMPS.with_borrow_mut(|lights| {
        lights.clear();
        for (p, s, c) in rows {
            if p[3] as u32 % 8 != 0 || c[3] < 2.9 {
                continue;
            }
            let power = Vec3::new(c[0], c[1], c[2]).normalize_or_zero() * 3.;
            lights.push(Light {
                position: [p[0], p[2] + c[3], p[1]],
                intensity: power.into(),
                range: (s[2] * 1.6).clamp(7., 20.),
                _pad: 0,
            });
        }
    })
}

#[derive(Default)]
struct Batch {
    meshes: BTreeMap<[u8; 4], Mesh>,
    panes: usize,
    shops: usize,
}
impl Batch {
    fn add(&mut self, center: Vec3, vertices: &[V], indices: &[u32], family: Option<&FacadeChunk>) {
        for tri in indices.chunks_exact(3) {
            let v = [
                vertices[tri[0] as usize],
                vertices[tri[1] as usize],
                vertices[tri[2] as usize],
            ];
            let p = v.map(|v| Vec3::from(v.position));
            let mid = (p[0] + p[1] + p[2]) / 3.;
            let delta = mid - center;
            if delta.x * delta.x + delta.z * delta.z > 125. * 125. {
                continue;
            }
            let cross = (p[1] - p[0]).cross(p[2] - p[0]);
            if !cross.is_finite() || cross.length_squared() < 1e-14 {
                continue;
            }
            let mut color = v[0].color;
            let mut glow = 0;
            if let Some(chunk) = family {
                let kind = chunk
                    .geometry
                    .attributes
                    .get(tri[0] as usize)
                    .map(|a| a.detail[2] as i32);
                match chunk.family {
                    F::Display => {
                        glow = 2;
                        self.shops += 1;
                        color = [0.13, 0.10, 0.07];
                    }
                    F::ShopSign => glow = 3,
                    F::Finish if matches!(kind, Some(7 | 16)) && chunk.geometry.attributes[tri[0] as usize].detail[0] >= 299.5 => {
                        self.panes += 1;
                        let household = (chunk.geometry.attributes[tri[0] as usize].detail[3] * 0.5 + 0.001).floor() as i32;
                        if household < 498 && household.rem_euclid(5) < 2 { glow = 1; }
                        color = [0.022, 0.032, 0.04];
                    }
                    F::Atlas if kind == Some(1) => {
                        self.panes += 1;
                        // Stable occupancy across both triangles of a pane.
                        let floor = (mid.y / 3.2).floor() as i32;
                        let bay = ((mid.x + mid.z) * 0.27).floor() as i32;
                        if (bay * 31 + floor * 17).rem_euclid(5) < 2 {
                            glow = 1;
                        }
                        color = [0.04, 0.055, 0.075];
                    }
                    _ => {}
                }
            }
            let [r, g, b] = color.map(|c| (c.clamp(0.0, 1.0).sqrt() * 12.).round() as u8);
            let mesh = self.meshes.entry([r, g, b, glow]).or_default();
            let start = mesh.vertices.len() as u32;
            for k in 0..3 {
                let n = Vec3::from(v[k].normal)
                    .try_normalize()
                    .unwrap_or_else(|| cross.normalize());
                mesh.vertices.push(Vertex {
                    position: p[k] - center,
                    normal: n,
                    uv: Vec2::ZERO,
                });
            }
            mesh.indices.extend([start, start + 1, start + 2]);
        }
    }
    fn facade(&mut self, center: Vec3, c: &FacadeChunk, indices: &[u32]) {
        if matches!(c.family, F::RoofFitting(_)) {
            return;
        }
        self.add(center, &c.geometry.vertices, indices, Some(c))
    }
}
const SLOTS: usize = 12;
struct Live {
    epoch: u32,
    origin: Vec3,
    gpu: Gpu,
    renderer: solstice_render::Renderer,
    cars: Vec<u32>,
    last: Instant,
    frames: u64,
    hour: f32,
}
impl Renderer {
    pub fn lab_shutdown() {
        LIVE.with_borrow_mut(|slot| {
            if let Some(live) = slot.take() {
                let _ = live.gpu.device.poll(wgpu::PollType::wait_indefinitely());
                drop(live);
            }
        });
    }
    pub fn lab_prepare(&self, cache: &Cache<PreparedTile>, camera: sop_core::Camera, epoch: u32) {
        if !enabled() {
            return;
        }
        let center = Vec3::from(camera.eye.map(|v| v as f32));
        LIVE.with_borrow_mut(|slot| {
            if let Some(live) = slot {
                if live.epoch == epoch
                    && live.gpu.device == self.device
                    && (live.origin - center).xz_dist() < 50.
                {
                    return;
                }
                *slot = None;
                WAIT.set(None);
            }
            let dir = Vec3::from(camera.target.map(|v| v as f32)) - center;
            if dir.normalize_or_zero().y.abs() > 0.85 || cache.counts().required_missing != 0 {
                return;
            }
            if WAIT.with_borrow_mut(|w| w.get_or_insert_with(Instant::now).elapsed().as_secs_f32())
                < 1.6
            {
                return;
            }
            let start = Instant::now();
            let mut batch = Batch::default();
            let mut walls = 0;
            for row in cache.residents() {
                let Some(tile) = &row.payload else { continue };
                let near = |[lo, hi]: [[f32; 3]; 2]| {
                    lo[0] - center.x <= 130.
                        && center.x - hi[0] <= 130.
                        && lo[2] - center.z <= 130.
                        && center.z - hi[2] <= 130.
                };
                for c in tile
                    .chunks
                    .iter()
                    .filter(|c| near(c.bounds) && c.visibility.visible(true, false))
                {
                    batch.add(center, &c.vertices, &c.indices, None)
                }
                let close = self
                    .pages
                    .get(&row.ticket)
                    .and_then(|p| p.close.as_ref())
                    .map(|p| p.lab_walls())
                    .unwrap_or_default();
                let ids = close.iter().map(|w| w.primary.key.wall).collect::<Vec<_>>();
                let masks = close
                    .first()
                    .map(|w| {
                        sop_world::building_close::masked_indices(
                            &w.primary.source,
                            &tile.facade_chunks,
                            &ids,
                        )
                        .expect("live facade links")
                    })
                    .unwrap_or_default();
                let mut shell = 0;
                for c in &tile.facade_chunks {
                    let mut indices = c.geometry.indices.as_slice();
                    if matches!(c.family, F::Shell | F::OsmBuilding) {
                        if let Some(m) = masks.get(shell) {
                            indices = &m.indices
                        }
                        shell += 1;
                    }
                    if near(c.geometry.bounds) {
                        batch.facade(center, c, indices)
                    }
                }
                for w in close {
                    walls += 1;
                    for c in &w.chunks {
                        batch.facade(center, c, &c.geometry.indices)
                    }
                }
            }
            if walls == 0 {
                return;
            }
            let mut scene = SceneAsset::default();
            let hour = std::env::var("SOP_LAB_HOUR")
                .ok()
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(22.);
            let night = !(6.0..20.0).contains(&hour);
            let mut levels = 0;
            for ([r, g, b, glo], mesh) in batch.meshes {
                let base = [r, g, b].map(|v| ((v as f32 / 12.).powi(2)).max(0.015));
                let emit = if night && mode() != "unlit" {
                    match glo {
                        1 => [0.048, 0.027, 0.012],
                        2 => [0.085, 0.057, 0.031],
                        3 => [0.032, 0.021, 0.012],
                        _ => [0.; 3],
                    }
                } else {
                    [0.; 3]
                };
                let index = scene.meshes.len() as u32;
                let vm = build_virtual_mesh(&mesh, &Default::default());
                levels += vm.clusters.len();
                scene.meshes.push(vm);
                scene.materials.push(Material {
                    base_color: [base[0], base[1], base[2], 1.],
                    emissive: emit,
                    roughness: if glo > 0 { 0.32 } else { 0.8 },
                    flags: Material::TWO_SIDED,
                    ..Default::default()
                });
                scene.instances.push(Instance {
                    mesh: index,
                    material: index,
                    transform: Mat4::IDENTITY,
                });
            }
            let mut cars = Vec::new();
            {
                for mesh in CARS.lock().unwrap().iter() {
                    let index = scene.meshes.len() as u32;
                    scene
                        .meshes
                        .push(build_virtual_mesh(mesh, &Default::default()));
                    scene.materials.push(Material {
                        base_color: [0.18, 0.23, 0.29, 1.],
                        roughness: 0.35,
                        metallic: 0.6,
                        ..Default::default()
                    });
                    cars.push(scene.instances.len() as u32);
                    for _ in 0..SLOTS {
                        scene.instances.push(Instance {
                            mesh: index,
                            material: index,
                            transform: Mat4::IDENTITY,
                        });
                    }
                }
            }
            if night {
                LAMPS.with_borrow(|lights| {
                    for l in lights {
                        let pos = Vec3::from(l.position) - center;
                        if pos.length() < 115. {
                            scene.lights.push(Light {
                                position: pos.into(),
                                ..*l
                            });
                        }
                    }
                });
            }
            let limits = self.device.limits();
            let gpu = Gpu {
                adapter: self.adapter.clone(),
                adapter_info: self.adapter.get_info(),
                device: self.device.clone(),
                queue: self.queue.clone(),
                fallbacks: Fallbacks::for_limits(&limits),
                limits,
                block_compressed_textures: self
                    .device
                    .features()
                    .contains(wgpu::Features::TEXTURE_COMPRESSION_BC),
            };
            let loaded = paginate(&scene);
            let mut settings = solstice_render::RendererSettings::default();
            settings.apply_quality(solstice_render::Quality::High);
            settings.debug_view = match mode() {
                "clusters" => solstice_render::DebugView::Clusters,
                "voxels" => solstice_render::DebugView::Voxels,
                "diffuse" => solstice_render::DebugView::DiffuseGi,
                _ => solstice_render::DebugView::Lit,
            };
            let mut renderer = solstice_render::Renderer::new(
                &gpu,
                &loaded,
                wgpu::TextureFormat::Rgba8Unorm,
                settings,
            );
            for &base in &cars {
                for i in 0..SLOTS {
                    renderer.set_instance_movable(base + i as u32, true);
                }
            }
            tracing::info!(
                mode = mode(),
                hour,
                walls,
                windows = batch.panes,
                shops = batch.shops,
                lights = scene.lights.len(),
                cars = cars.len(),
                objects = scene.meshes.len(),
                clusters = levels,
                pages = loaded.scene.pages.len(),
                triangles = scene.unique_source_triangles(),
                seconds = start.elapsed().as_secs_f32(),
                "Solstice full scene"
            );
            *slot = Some(Live {
                epoch,
                origin: center,
                gpu,
                renderer,
                cars,
                last: Instant::now(),
                frames: 0,
                hour,
            });
        });
    }
}
trait Horizontal {
    fn xz_dist(self) -> f32;
}
impl Horizontal for Vec3 {
    fn xz_dist(self) -> f32 {
        self.x.hypot(self.z)
    }
}

pub(crate) fn draw(
    r: &Renderer,
    c: sop_core::Camera,
    lighting: &[u8],
    view: &wgpu::TextureView,
    [w, h]: [u32; 2],
    frame: Option<u64>,
) -> Option<DrawStats> {
    LIVE.with_borrow_mut(|slot| {
        let live = slot.as_mut()?;
        let eye = Vec3::from(c.eye.map(|x| x as f32));
        let forward = Vec3::from(std::array::from_fn::<_, 3, _>(|i| {
            (c.target[i] - c.eye[i]) as f32
        }))
        .normalize();
        let yaw = if forward.y.abs() > 0.9999 {
            let up = Vec3::from(c.up.map(|x| x as f32));
            (-up.x).atan2(-up.z)
        } else {
            (-forward.x).atan2(-forward.z)
        };
        let camera = Camera {
            position: eye - live.origin,
            yaw,
            pitch: forward.y.clamp(-1., 1.).asin(),
            fov_y: (c.fov as f32).to_radians(),
            near: c.near as f32,
        };
        let hour = f32::from_ne_bytes(lighting[76..80].try_into().unwrap());
        let mut env = TimeOfDay {
            day: 175.,
            hours: hour,
        }
        .environment(
            &Place {
                latitude: 50.08,
                north: 0.,
            },
            &Environment::default(),
        );
        if mode() == "no-gi" {
            env.gi_intensity = 0.;
        }
        let mut counts = [0usize; 12];
        if let Some(bank) = &r.city_cars {
            for (class, model) in bank.lab_cars() {
                if class >= live.cars.len() || counts[class] >= SLOTS {
                    continue;
                }
                let transform =
                    Mat4::from_translation(-live.origin) * Mat4::from_cols_array_2d(&model);
                if transform.w_axis.truncate().length() > 120. {
                    continue;
                }
                let id = live.cars[class] + counts[class] as u32;
                live.renderer.set_instance_hidden(id, false);
                live.renderer.move_instance(id, transform);
                counts[class] += 1;
            }
        }
        for (i, &base) in live.cars.iter().enumerate() {
            for n in counts[i]..SLOTS {
                live.renderer.set_instance_hidden(base + n as u32, true);
            }
        }
        let dt = live.last.elapsed().as_secs_f32().clamp(0.001, 0.1);
        live.last = Instant::now();
        live.renderer
            .render(&live.gpu, &camera, &env, view, (w, h), dt);
        live.frames += 1;
        let s = live.renderer.stats();
        if live.frames % 60 == 0 || frame.is_none() && live.frames < 3 {
            let times = live.renderer.section_times().unwrap_or_default();
            tracing::info!(
                ?frame,
                hour,
                requested = live.hour,
                cars = counts.iter().sum::<usize>(),
                triangles = s.triangles,
                clusters = s.clusters,
                dropped = s.dropped + s.shadow_dropped,
                ms = times.iter().sum::<f32>(),
                volume = times[7..13].iter().sum::<f32>(),
                screen = times[19],
                "Solstice full frame"
            );
        }
        Some(DrawStats {
            world_draws: u64::from(s.clusters > 0),
            world_chunks: s.clusters as u64,
            triangles: s.triangles as u64,
            ..Default::default()
        })
    })
}
