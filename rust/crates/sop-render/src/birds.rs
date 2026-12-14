//! Source pigeon and gull extraction. Reuse the double-sided vertex-colour
//! Lambert renderer and atmosphere. Only the flat outline casts shadows.
use super::{Instance, Ready};
use crate::{Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use glam::{DMat4, DQuat, DVec3};
use sop_core::birds::{Birds, CLOSE, Habitat, MOST, Motion, Pose, Species, View};
use sop_world::models::birds::{Geometry, VERTEX_BYTES};
use std::{ops::Range, sync::Mutex};
const CAP: usize = MOST + 5 * CLOSE;
const FRAME: usize = CAP * size_of::<Instance>();
pub const GPU_BYTES: usize = VERTEX_BYTES + 3 * FRAME;
// Includes bounded encoded GLB, decoder, expanded vertices and cold upload.
pub const CPU_BYTES: usize =
    2 * 1024 * 1024 + size_of::<Bank>() + FRAME + size_of::<Option<Box<Bank>>>();
pub(super) struct Bank {
    geometry: wgpu::Buffer,
    parts: [Range<u32>; 6],
    instances: [wgpu::Buffer; 2],
    binds: [wgpu::BindGroup; 2],
    upload: Mutex<Upload>,
}
struct Upload {
    data: Vec<Instance>,
    count: [usize; 6],
    slot: usize,
    dirty: bool,
}
fn base(part: usize) -> usize {
    if part == 0 {
        0
    } else {
        MOST + (part - 1) * CLOSE
    }
}
fn tint(hex: u32, detail: bool) -> [f32; 4] {
    let channel = |shift: u32| {
        let v = f64::from((hex >> shift) & 255) / 255.;
        let linear = if v < 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        };
        (if detail { linear * 1.45 + 0.54 } else { linear }) as f32
    };
    // Negative fourth component selects Source FrontSide on the detailed GLB.
    [
        channel(16),
        channel(8),
        channel(0),
        if detail { -1. } else { 1. },
    ]
}
impl Upload {
    fn new() -> Result<Self> {
        let mut data = Vec::new();
        data.try_reserve_exact(CAP)?;
        ensure!(data.capacity() == CAP, "fixed bird instance capacity");
        data.resize(
            CAP,
            Instance {
                matrix: [[0.; 4]; 4],
                colour: [0.; 4],
            },
        );
        Ok(Self {
            data,
            count: [0; 6],
            slot: 0,
            dirty: false,
        })
    }
    fn put(&mut self, part: usize, matrix: DMat4, colour: [f32; 4]) {
        let i = base(part) + self.count[part];
        debug_assert!(i < base(part + 1));
        self.count[part] += 1;
        let instance = Instance {
            matrix: matrix.as_mat4().to_cols_array_2d(),
            colour,
        };
        if self.data[i] != instance {
            self.data[i] = instance;
            self.dirty = true;
        }
    }
    fn emit(&mut self, p: Pose, street: Option<(DVec3, f64)>) {
        let close = p.species == Species::Pigeon
            && self.count[1] + self.count[3] < CLOSE
            && street.is_some_and(|(eye, reach)| {
                p.position.distance_squared(eye) <= (0.72 * reach).powi(2)
            });
        let colour = tint(p.colour, close);
        if !close {
            self.put(0, p.silhouette, colour);
            return;
        }
        let scale = DVec3::splat(p.size);
        match p.motion {
            Motion::Perched { phase, walking } => {
                let root = DMat4::from_scale_rotation_translation(scale, p.orientation, p.position);
                self.put(1, root, colour);
                let dip = if walking {
                    0.
                } else {
                    (phase * 2.4).sin().max(0.).powi(4)
                };
                let bob = if walking { (phase * 14.).sin() } else { 0. };
                let pivot = DVec3::new(
                    0.037 + 0.010 * bob + 0.046 * dip,
                    0.127 + 0.003 * bob - 0.059 * dip,
                    0.,
                );
                self.put(
                    2,
                    root * DMat4::from_rotation_translation(
                        DQuat::from_rotation_z(-1.09 * dip),
                        pivot,
                    ),
                    colour,
                );
            }
            Motion::Flying { angle } => {
                let root = DMat4::from_scale_rotation_translation(
                    scale,
                    p.orientation * DQuat::from_rotation_z(-0.40),
                    p.position,
                );
                self.put(3, root, colour);
                for (i, side) in [1., -1.].into_iter().enumerate() {
                    let pivot = DVec3::new(0.029, 0.144, -side * 0.027);
                    self.put(
                        4 + i,
                        root * DMat4::from_rotation_translation(
                            DQuat::from_rotation_x(side * angle),
                            pivot,
                        ),
                        colour,
                    );
                }
            }
        }
    }
}
impl Renderer {
    pub async fn prepare_birds(&mut self, source: &Geometry) -> Result<()> {
        use wgpu::BufferUsages as Usage;
        let kit = self
            .umbrellas
            .as_mut()
            .context("missing Lambert instance kit")?;
        ensure!(
            kit.birds.is_none()
                && source.vertices.len() * size_of::<sop_world::models::umbrellas::Vertex>()
                    == VERTEX_BYTES,
            "pigeon mesh owner"
        );
        let upload = Mutex::new(Upload::new()?);
        let limits = self.device.limits();
        ensure!(
            limits.max_buffer_size >= VERTEX_BYTES as u64
                && (kit.vertex_instances || limits.max_storage_buffer_binding_size >= FRAME as u64),
            "wildlife buffer limits"
        );
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let geometry = crate::buffer_upload::create(
            &self.device,
            "Source pigeon parts and silhouette",
            bytemuck::cast_slice(&source.vertices),
            Usage::VERTEX,
        );
        let layout = kit.pipeline.get_bind_group_layout(1);
        let instances = std::array::from_fn(|_| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Source bird transforms"),
                size: FRAME as u64,
                usage: Usage::COPY_DST
                    | if kit.vertex_instances {
                        Usage::VERTEX
                    } else {
                        Usage::STORAGE
                    },
                mapped_at_creation: false,
            })
        });
        let binds = std::array::from_fn(|i| {
            let entries = [wgpu::BindGroupEntry {
                binding: 0,
                resource: instances[i].as_entire_binding(),
            }];
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source bird instances"),
                layout: &layout,
                entries: if kit.vertex_instances { &[] } else { &entries },
            })
        });
        let validation = validation.pop();
        let oom = oom.pop();
        let (validation, oom) = (validation.await, oom.await);
        ensure!(
            validation.is_none() && oom.is_none(),
            "wildlife GPU preparation: {validation:?} {oom:?}"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        kit.birds = Some(Box::new(Bank {
            geometry: geometry?,
            parts: source.parts.clone(),
            instances,
            binds,
            upload,
        }));
        Ok(())
    }
    pub fn stage_birds(
        &self,
        birds: &mut Birds,
        v: View,
        world: &impl Habitat,
        street: Option<(DVec3, f64)>,
    ) -> Result<()> {
        let bank = self
            .umbrellas
            .as_ref()
            .and_then(|u| u.birds.as_ref())
            .context("missing bird renderer")?;
        let mut u = bank.upload.lock().unwrap();
        let old = u.count;
        u.count.fill(0);
        birds.poses(v, world, |p| u.emit(p, street));
        u.dirty |= old != u.count;
        ensure!(
            u.count[0] + u.count[1] + u.count[3] == birds.count()
                && u.count[1] == u.count[2]
                && u.count[3] == u.count[4]
                && u.count[4] == u.count[5],
            "bird pose ownership"
        );
        Ok(())
    }
    pub fn bird_counts(&self) -> Option<[usize; 3]> {
        let c = self
            .umbrellas
            .as_ref()?
            .birds
            .as_ref()?
            .upload
            .lock()
            .unwrap()
            .count;
        Some([c[0], c[1], c[3]])
    }
    pub(crate) fn flush_birds(&self) -> (u64, u64) {
        let Some(bank) = self.umbrellas.as_ref().and_then(|u| u.birds.as_ref()) else {
            return (0, 0);
        };
        let mut u = bank.upload.lock().unwrap();
        if !u.dirty {
            return (0, 0);
        }
        u.dirty = false;
        let Some(last) = u.count.iter().rposition(|&n| n > 0) else {
            return (0, 0);
        };
        u.slot ^= 1;
        let bytes = bytemuck::cast_slice(&u.data[..base(last) + u.count[last]]);
        self.queue.write_buffer(&bank.instances[u.slot], 0, bytes);
        (bytes.len() as u64, 1)
    }
}
impl Ready {
    pub(crate) fn draw_birds(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        stats: &mut DrawStats,
        shadow: bool,
    ) {
        let Some(bank) = &self.birds else { return };
        let u = bank.upload.lock().unwrap();
        if u.dirty
            || if shadow {
                u.count[0] == 0
            } else {
                u.count == [0; 6]
            }
        {
            return;
        }
        pass.set_pipeline(if shadow { &self.shadow } else { &self.pipeline });
        pass.set_bind_group(1, &bank.binds[u.slot], &[]);
        pass.set_vertex_buffer(0, bank.geometry.slice(..));
        for (i, &n) in u.count.iter().enumerate().take(if shadow { 1 } else { 6 }) {
            if n == 0 {
                continue;
            }
            let start = base(i);
            let instances = if self.vertex_instances {
                pass.set_vertex_buffer(
                    1,
                    bank.instances[u.slot].slice((start * 80) as u64..((start + n) * 80) as u64),
                );
                0..n as u32
            } else {
                start as u32..(start + n) as u32
            };
            pass.draw(bank.parts[i].clone(), instances);
            stats.actor_draws += 1;
            stats.triangles += bank.parts[i].len() as u64 / 3 * n as u64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(motion: Motion) -> Pose {
        Pose {
            species: Species::Pigeon,
            motion,
            position: DVec3::new(0., 2., 0.),
            orientation: DQuat::IDENTITY,
            size: 1.,
            colour: 0x7d858f,
            silhouette: DMat4::IDENTITY,
        }
    }
    #[test]
    fn close_parts_use_one_shared_limit_and_switch_back_to_outline() {
        let mut u = Upload::new().unwrap();
        let eye = Some((DVec3::ZERO, 30.));
        let perched = sample(Motion::Perched {
            phase: 0.,
            walking: false,
        });
        u.emit(perched, eye);
        assert_eq!(u.data[base(2)].matrix[3], [0.037, 2.127, 0., 1.]);
        let flying = sample(Motion::Flying { angle: 0.73 });
        for _ in 1..CLOSE {
            u.emit(flying, eye);
        }
        assert_eq!(u.data[base(4)].matrix[3][2], -0.027);
        assert_eq!(u.data[base(5)].matrix[3][2], 0.027);
        assert_ne!(u.data[base(4)].matrix[1], u.data[base(5)].matrix[1]);
        for _ in CLOSE..MOST {
            u.emit(perched, eye);
        }
        assert_eq!(
            u.count,
            [MOST - CLOSE, 1, 1, CLOSE - 1, CLOSE - 1, CLOSE - 1]
        );
        assert_eq!(u.data[base(1)].colour[3], -1.);
        assert_eq!(u.data[0].colour[3], 1.);
        u.count.fill(0);
        u.emit(
            Pose {
                species: Species::Gull,
                ..flying
            },
            eye,
        );
        u.emit(flying, None);
        u.emit(perched, Some((DVec3::X * 22., 30.)));
        assert_eq!(u.count, [3, 0, 0, 0, 0, 0]);
    }
    #[test]
    fn both_lambert_transports_keep_silhouette_and_front_side() {
        for vertex in [true, false] {
            let code = super::super::shader(vertex).unwrap();
            let module = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap();
        }
    }
}
