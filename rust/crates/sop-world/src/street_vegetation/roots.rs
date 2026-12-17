//! treeRoots.ts. Geometry is cosmetic and never changes the collision grid.
use super::{Ground, litter::Tree};
use crate::tree_instances::Random;
use anyhow::{Result, ensure};
use std::f64::consts::{PI, TAU};
pub const LIMIT: usize = 8;
pub const VERTICES: usize = LIMIT * (5 * 8 * 7 + 20 * 4);
pub const INDICES: usize = LIMIT * (5 * 7 * 6 + 20 * 3) * 6;
pub const BYTES: usize = VERTICES * 48 + INDICES * 2;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    colour: [f32; 4],
}
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    soil: Vec<u16>,
    pub solid: u32,
}
impl Mesh {
    fn new() -> Result<Self> {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut soil = Vec::new();
        vertices.try_reserve_exact(VERTICES)?;
        indices.try_reserve_exact(INDICES)?;
        soil.try_reserve_exact(20 * 3 * 6 * LIMIT)?;
        Ok(Self {
            vertices,
            indices,
            soil,
            solid: 0,
        })
    }
    fn finish(&mut self) {
        self.solid = self.indices.len() as u32;
        self.indices.extend_from_slice(&self.soil);
        for &[a, b, c] in self.indices.as_chunks::<3>().0 {
            let [p, q, r] = [a, b, c].map(|i| self.vertices[i as usize].position.map(f64::from));
            let [x, y, z] = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let [u, v, w] = [r[0] - p[0], r[1] - p[1], r[2] - p[2]];
            let n = [y * w - z * v, z * u - x * w, x * v - y * u];
            for i in [a, b, c] {
                for (d, e) in self.vertices[i as usize].normal.iter_mut().zip(n) {
                    *d = (f64::from(*d) + e) as f32;
                }
            }
        }
        for v in &mut self.vertices {
            let [x, y, z] = v.normal;
            let length = x.hypot(y).hypot(z);
            if length > 0. {
                v.normal = v.normal.map(|c| c / length);
            }
        }
    }
    fn fringe(&mut self, tree: Tree, z: f64, g: &mut impl Ground) -> Result<()> {
        let [x, y] = tree.point;
        let mut edge = Random::new(tree.seed ^ 99089);
        let first = self.vertices.len() as u16;
        for j in 0..20u16 {
            let (sin, cos) = (f64::from(j) * TAU / 20.).sin_cos();
            let extent = tree.radius * (0.119 + edge.next_unit() * 0.038);
            let mut active = true;
            for k in 0..4u16 {
                let d = extent * [0.18, 0.43, 0.69, 1.][k as usize];
                let p = [x + d * cos, y + d * sin];
                let h = g.height(p)?;
                let (position, colour) = if active
                    && g.grass(p)?
                    && let Some(h) = h
                    && (h - z).abs() < 0.55
                {
                    (
                        [p[0], h + 0.012, -p[1]].map(|v| v as f32),
                        [0.68, 0.46, 0.25, [0.95, 0.83, 0.4, 0.][k as usize]],
                    )
                } else {
                    active = false;
                    let at = if k == 0 {
                        [x, z, -y].map(|v| v as f32)
                    } else {
                        let prev = self.vertices.last_mut().unwrap();
                        prev.colour[3] = 0.;
                        prev.position
                    };
                    (at, [0.; 4])
                };
                self.vertices.push(Vertex {
                    position,
                    normal: [0.; 3],
                    uv: p.map(|v| (v * 1.6) as f32),
                    colour,
                });
                if k > 0 {
                    let i = first + j * 4 + k;
                    let next = first + ((j + 1) % 20) * 4 + k;
                    self.soil
                        .extend_from_slice(&[i - 1, i, next, i - 1, next, next - 1]);
                }
            }
        }
        Ok(())
    }
    fn root(
        &mut self,
        t: Tree,
        z: f64,
        phase: f64,
        k: u32,
        r: &mut Random,
        g: &mut impl Ground,
    ) -> Result<()> {
        let [x, y] = t.point;
        let (dy, dx) = (phase + (f64::from(k) + r.next_unit() * 0.44) * TAU / 5.).sin_cos();
        let bend = (r.next_unit() - 0.5) * 0.065;
        let length = 0.14 + r.next_unit() * 0.066;
        let width = 0.015 + r.next_unit() * 0.012;
        let shoulder = 0.095 + r.next_unit() * 0.04;
        let start = self.vertices.len();
        let shift = r.next_unit();
        let mut previous = z;
        let mut end = [[0.; 2]; 7];
        for i in 0..8 {
            let u = f64::from(i) / 7.;
            let d = t.radius * (0.029 + u * (length - 0.029));
            let w = t.radius * width * (1. - 0.82 * u);
            let curve = t.radius * bend * u * (5. * u).sin();
            let a = x + d * dx - curve * dy;
            let b = y + d * dy + curve * dx;
            let Some(h) = g.height([a, b])? else { break };
            let left = [a - dy * w, b + dx * w];
            let right = [a + dy * w, b - dx * w];
            if !g.grass([a, b])?
                || (h - previous).abs() > 0.27
                || !g.grass(left)?
                || !g.grass(right)?
            {
                break;
            }
            previous = h;
            let rise =
                t.radius * (shoulder * (1. - u).powi(5) + 0.012 * (1. - u) - 0.012 * u.powi(3));
            if h - z > rise + 0.05 || (h - z).abs() > 0.4 {
                break;
            }
            let (Some(l), Some(r)) = (g.height(left)?, g.height(right)?) else {
                break;
            };
            if (h - l).abs().max((h - r).abs()) > 0.24 {
                break;
            }
            for (j, point) in end.iter_mut().enumerate() {
                let s = j as f64 / 6.;
                let (across, arc) = ((s - 0.5) * PI).sin_cos();
                let p = a - dy * w * across;
                let q = b + dx * w * across;
                *point = [p, q];
                let floor = h + across.abs() * ((if across > 0. { l } else { r }) - h);
                let height = floor.min(z) + rise * arc - 0.055 * (1. - arc);
                let id = self.vertices.len() as u16;
                let tint = (0.42 + 1.24 * arc) * (1. - 0.23 * u);
                self.vertices.push(Vertex {
                    position: [p, height, -q].map(|v| v as f32),
                    normal: [0.; 3],
                    uv: [shift + s * 0.32, (d - rise) * 1.1].map(|v| v as f32),
                    colour: [tint, 0.96 * tint, 0.89 * tint, 1.].map(|v| v as f32),
                });
                if i > 0 && j > 0 {
                    self.indices
                        .extend_from_slice(&[id - 8, id - 1, id, id - 8, id, id - 7]);
                }
            }
        }
        if self.vertices.len() > start {
            for (v, p) in self
                .vertices
                .iter_mut()
                .rev()
                .take(7)
                .zip(end.into_iter().rev())
            {
                if let Some(h) = g.height(p)? {
                    v.position[1] = v.position[1].min((h - 0.055) as f32);
                }
            }
        }
        Ok(())
    }
}

pub struct Builder {
    trees: Vec<Tree>,
    at: usize,
    count: usize,
    current: Option<(Tree, f64, f64, Random, u32)>,
    mesh: Mesh,
}
impl Builder {
    pub fn new(mut trees: Vec<Tree>) -> Result<Self> {
        trees.sort_unstable_by(|a, b| a.distance.total_cmp(&b.distance).then(a.seed.cmp(&b.seed)));
        Ok(Self {
            trees,
            at: 0,
            count: 0,
            current: None,
            mesh: Mesh::new()?,
        })
    }
    pub fn step(&mut self, g: &mut impl Ground) -> Result<bool> {
        if let Some((tree, z, phase, mut rng, start)) = self.current {
            let before = (
                self.mesh.vertices.len(),
                self.mesh.indices.len(),
                self.mesh.soil.len(),
            );
            let result = (|| -> Result<()> {
                if start == 0 {
                    self.mesh.fringe(tree, z, g)?;
                }
                for k in start..if start == 0 { 2 } else { 5 } {
                    self.mesh.root(tree, z, phase, k, &mut rng, g)?;
                }
                Ok(())
            })();
            if let Err(e) = result {
                self.mesh.vertices.truncate(before.0);
                self.mesh.indices.truncate(before.1);
                self.mesh.soil.truncate(before.2);
                return Err(e);
            }
            if start == 0 {
                self.current = Some((tree, z, phase, rng, 2));
                return Ok(false);
            }
            self.current = None;
        }
        while self.at < self.trees.len() && self.count < LIMIT {
            let t = self.trees[self.at];
            if t.distance > 15. {
                break;
            }
            if t.radius >= 2.8
                && g.grass(t.point)?
                && let Some(z) = g.height(t.point)?
            {
                let mut rng = Random::new(t.seed);
                self.current = Some((t, z, rng.next_unit() * TAU, rng, 0));
                self.count += 1;
                self.at += 1;
                return Ok(false);
            }
            self.at += 1;
        }
        Ok(true)
    }
    pub fn finish(mut self) -> Result<Mesh> {
        ensure!(self.current.is_none(), "unfinished tree roots");
        self.mesh.finish();
        Ok(self.mesh)
    }
}
