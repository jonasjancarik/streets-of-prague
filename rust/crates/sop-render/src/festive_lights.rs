//! Resident tile inputs used by christmasTree.ts after the tree bulbs.
use super::{Catalogue, Instance, Locations};
use anyhow::{Result, ensure};
use sop_world::{bounded::World, streaming::Ticket, tree_instances::Random};

pub type Anchor<'a> = (Ticket, [f64; 2], &'a World);
pub const BULBS: usize = 32768;
const FENCE: usize = 4896;
const POOL: usize = 7 * 40 * 6;
pub const CPU: usize = (FENCE + 4 * POOL) * 44 * 2 + BULBS * (80 + 12) + 4096;
struct Patch {
    site: usize,
    first: usize,
    source: Vec<[f32; 11]>,
    vertices: Vec<[f32; 11]>,
    dirty: bool,
}
pub(super) struct Lights {
    tickets: [Option<Ticket>; 4],
    seed: u32,
    patches: Vec<Patch>,
    centres: Vec<[f32; 3]>,
}
impl Lights {
    pub fn new(catalogue: &Catalogue, data: &[u8]) -> Result<Self> {
        let mut centres = Vec::new();
        centres.try_reserve_exact(BULBS)?;
        let mut patches = Vec::new();
        patches.try_reserve_exact(5)?;
        for &[site, anchor, kind, start, n] in &catalogue.ranges {
            if anchor != 0 || !(kind == 6 || (site == 2 && kind == 2)) {
                continue;
            }
            let n = n as usize;
            ensure!(
                n == if kind == 6 { POOL } else { FENCE } && patches.len() < 5,
                "Source pool or fence topology"
            );
            let first = start as usize * 44;
            let mut source = Vec::new();
            source.try_reserve_exact(n)?;
            for row in data[first..first + n * 44].as_chunks::<44>().0 {
                source.push(std::array::from_fn(|i| {
                    f32::from_le_bytes(row[i * 4..i * 4 + 4].try_into().unwrap())
                }));
            }
            let mut vertices = Vec::new();
            vertices.try_reserve_exact(n)?;
            patches.push(Patch {
                site: site as usize,
                first,
                source,
                vertices,
                dirty: false,
            });
        }
        ensure!(patches.len() == 5, "tree light anchors");
        Ok(Self {
            tickets: [None; 4],
            seed: catalogue.crown_seed,
            patches,
            centres,
        })
    }
    pub fn stage(&mut self, anchors: [Option<Anchor<'_>>; 4]) -> Result<bool> {
        let tickets = anchors.map(|a| a.map(|a| a.0));
        if self.tickets == tickets {
            return Ok(false);
        }
        let mut rng = Random::new(self.seed);
        if tickets[2] != self.tickets[2] {
            self.centres.clear();
            if let Some((_, [x, y], world)) = anchors[2]
                && let Some(t) = &world.standing
            {
                for i in 0..t.stats.count - t.stats.shrubs - t.stats.conifers {
                    let Some(m) = t.rest_matrix(i) else { continue };
                    let e = m.map(f64::from);
                    let wide = e[0].hypot(e[1]).hypot(e[2]);
                    let distance = (e[12] - x).hypot(e[14] + y);
                    if wide < 2. || !(4.55..=70.).contains(&distance) {
                        continue;
                    }
                    let deep = e[4].hypot(e[5]).hypot(e[6]);
                    let n = (50. + wide * 20.).round().min(150.) as usize;
                    ensure!(
                        self.centres.len() + n <= BULBS,
                        "Wenceslas crown light budget"
                    );
                    for _ in 0..n {
                        let a = rng.next_unit() * std::f64::consts::TAU;
                        let up = rng.next_unit() * 1.5 - 0.75;
                        let at = (0.5 + 0.45 * rng.next_unit())
                            * (1. - (up / 0.8).powi(2)).max(0.).sqrt();
                        self.centres.push([
                            (e[12] + a.cos() * at * wide) as f32,
                            (e[13] + up * deep * 0.7) as f32,
                            (e[14] + a.sin() * at * wide) as f32,
                        ]);
                    }
                }
            }
        }
        for p in &mut self.patches {
            if tickets[p.site] == self.tickets[p.site] {
                continue;
            }
            p.dirty = false;
            let Some((_, [x, y], world)) = anchors[p.site] else {
                continue;
            };
            p.vertices.clear();
            p.vertices.extend_from_slice(&p.source);
            if p.vertices.len() == POOL {
                let foot = world.ground(x, y);
                for v in &mut p.vertices {
                    v[1] = (world.ground(x + f64::from(v[0]), y - f64::from(v[2])) - foot + 0.05)
                        as f32;
                }
            } else {
                // Source fence follows the crown draws. Reapply the shifts to
                // the same 15 vertical boards, cap and post on each side.
                let mut original = Random::new(self.seed);
                for (i, part) in p.vertices.as_chunks_mut::<36>().0.iter_mut().enumerate() {
                    if i % 17 < 15 {
                        original.next_unit();
                        let tint = (1.05 + 0.3 * rng.next_unit()) as f32;
                        for v in part.iter_mut() {
                            v[6..9].fill(tint);
                        }
                    }
                    let du = rng.next_unit() - original.next_unit();
                    let dv = original.next_unit() - rng.next_unit();
                    for v in part {
                        v[9] += du as f32;
                        v[10] += dv as f32;
                    }
                }
            }
            p.dirty = true;
        }
        self.tickets = tickets;
        Ok(true)
    }
    // The pools follow sampled ground. Include the current elevations
    // as well as the static mesh before computing either pass's bounds.
    pub(super) fn include_terrain(&self, groups: &mut [super::Extent; super::GROUPS]) {
        for patch in &self.patches {
            for v in &patch.vertices {
                groups[patch.site * 13].include([v[0], v[1], v[2]]);
            }
        }
    }
    pub fn flush(&mut self, queue: &wgpu::Queue, mesh: &wgpu::Buffer) -> (u64, u64) {
        let mut bytes = 0;
        let mut writes = 0;
        for p in &mut self.patches {
            if !std::mem::take(&mut p.dirty) {
                continue;
            }
            let raw = bytemuck::cast_slice(&p.vertices);
            queue.write_buffer(mesh, p.first as u64, raw);
            bytes += raw.len() as u64;
            writes += 1;
        }
        (bytes, writes)
    }
    pub fn append(&self, instances: &mut Vec<Instance>, locations: &Locations, dark: f32) {
        if dark <= 0. || locations[2][0].is_none() {
            return;
        }
        for &[x, y, z] in &self.centres {
            instances.push(Instance {
                matrix: [
                    [1., 0., 0., 0.],
                    [0., 1., 0., 0.],
                    [0., 0., 1., 0.],
                    [x, y, z, 1.],
                ],
                colour: [5., 0., 0., 1.],
            });
        }
    }
}
pub fn tetrahedron() -> [[f32; 11]; 12] {
    let r = 0.055 / 3f32.sqrt();
    let v = [[r, r, r], [-r, -r, r], [-r, r, -r], [r, -r, -r]];
    [2, 1, 0, 0, 3, 2, 1, 3, 0, 2, 3, 1].map(|i| {
        let [x, y, z] = v[i];
        [x, y, z, 0., 1., 0., 1., 1., 1., 0., 0.]
    })
}
