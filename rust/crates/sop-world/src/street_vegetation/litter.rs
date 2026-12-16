//! Authentic curled Source broadleaf litter; fixed3600 leaves, no rigid props.
use super::{Ground, finite};
use anyhow::{Result, ensure};
use glam::DVec3;
pub const REACH: f64 = 22.;
pub const LEAVES: usize = 3600;
pub const RIM: usize = 17;
pub const PER_LEAF: usize = 18;
pub const VERTICES: usize = LEAVES * PER_LEAF;
pub const INDICES: usize = LEAVES * RIM * 3;
pub const HEART: [[f64; 2]; RIM] = [
    [0., 0.6],
    [0.13, 0.39],
    [0.27, 0.23],
    [0.38, 0.07],
    [0.4, -0.09],
    [0.33, -0.25],
    [0.17, -0.33],
    [0.02, -0.25],
    [0.018, -0.52],
    [-0.018, -0.52],
    [-0.02, -0.25],
    [-0.17, -0.33],
    [-0.33, -0.25],
    [-0.4, -0.09],
    [-0.38, 0.07],
    [-0.27, 0.23],
    [-0.13, 0.39],
];
pub const MAPLE: [[f64; 2]; RIM] = [
    [0., 0.62],
    [0.12, 0.27],
    [0.44, 0.4],
    [0.3, 0.12],
    [0.55, 0.02],
    [0.3, -0.15],
    [0.31, -0.38],
    [0.035, -0.27],
    [0.018, -0.55],
    [-0.018, -0.55],
    [-0.035, -0.27],
    [-0.31, -0.38],
    [-0.3, -0.15],
    [-0.55, 0.02],
    [-0.3, 0.12],
    [-0.44, 0.4],
    [-0.12, 0.27],
];
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub centre: [f32; 3],
    pub corner: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub colour: [f32; 3],
    pub leaf: [f32; 2],
}
const _: () = assert!(std::mem::size_of::<Vertex>() == 64 && VERTICES <= u16::MAX as usize);
pub const VERTEX_BYTES: usize = VERTICES * 64;
pub const INDEX_BYTES: usize = INDICES * 2;
#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub point: [f64; 2],
    pub radius: f64,
    pub seed: u32,
    pub distance: f64,
}
impl Tree {
    /// Source typed matrices/yearly, still grouped broadleaf before shrub/conifer.
    pub fn from_source(matrix: [f32; 16], yearly: f32, eye: [f64; 2]) -> Option<Self> {
        let year = f64::from(yearly) % 4.;
        if (0.995..=1.5).contains(&year) {
            return None;
        }
        let point = [f64::from(matrix[12]), -f64::from(matrix[14])];
        let r = crate::source_math::hypot2(f64::from(matrix[0]), f64::from(matrix[2]))
            .max(crate::source_math::hypot2(f64::from(matrix[8]), f64::from(matrix[10])));
        let distance = crate::source_math::hypot2(point[0] - eye[0], point[1] - eye[1]);
        if distance > REACH + r || r < 0.3 {
            return None;
        }
        let seed = |x: f64| ((x * 100. + 0.5).floor().rem_euclid(4294967296.)) as u32;
        Some(Self {
            point,
            radius: r.min(7.),
            seed: seed(point[0]).wrapping_mul(73856093) ^ seed(point[1]).wrapping_mul(19349663),
            distance,
        })
    }
}
/// Same per-candidate mulberry32 as map/geo.ts, never the game's random source.
struct Random(u32);
impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4294967296.
    }
}
/// Source parameters and actual accepted sampler heights, never queried again
/// during upload/recovery. Recomputing the same f64 fan preserves final casts.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Leaf {
    point: [f64; 2],
    height: f64,
    turn: f64,
    size: f64,
    curl: f64,
    tone: f64,
    rank: f64,
    colour: [f32; 3],
    lobed: bool,
    heights: [f64; PER_LEAF],
}
const _: () = assert!(std::mem::size_of::<Leaf>() == 224);
pub const RECIPE_BYTES: usize = LEAVES * std::mem::size_of::<Leaf>();
impl Leaf {
    pub fn vertices(&self) -> [Vertex; PER_LEAF] {
        let shape = if self.lobed { MAPLE } else { HEART };
        let cs = self.turn.cos();
        let sn = self.turn.sin();
        let mut uv = [[0.; 2]; PER_LEAF];
        let mut corners = [[0.; 3]; PER_LEAF];
        let mut curls = [0.; PER_LEAF];
        let mut normals = [DVec3::ZERO; PER_LEAF];
        for i in 0..PER_LEAF {
            let (u, v, z) = if i == 0 {
                (0., 0., 0.006 + self.curl * 0.35)
            } else {
                let q = shape[i - 1];
                (q[0], q[1], self.curl * (0.3 + q[0].abs() * 1.8) + 0.002)
            };
            let dx = (u * cs - v * sn) * self.size;
            let dy = (u * sn + v * cs) * self.size;
            curls[i] = z;
            uv[i] = [u, v];
            corners[i] = [dx, self.heights[i] - self.height + z, -dy];
        }
        for j in 0..RIM {
            let ids = [0, 1 + (j + 1) % RIM, 1 + j];
            let [a, b, c] = ids;
            let vector = |i: usize| {
                DVec3::new(
                    corners[i][0] - corners[a][0],
                    self.heights[i] + curls[i] - self.heights[a] - curls[a],
                    corners[i][2] - corners[a][2],
                )
            };
            let n = vector(b).cross(vector(c));
            for i in ids {
                normals[i] += n;
            }
        }
        std::array::from_fn(|i| {
            let n = normals[i].normalize_or_zero();
            Vertex {
                centre: [
                    self.point[0] as f32,
                    (self.height + 0.006) as f32,
                    -self.point[1] as f32,
                ],
                corner: corners[i].map(|n| n as f32),
                normal: n.to_array().map(|n| n as f32),
                uv: uv[i].map(|n| n as f32),
                colour: self.colour,
                leaf: [self.tone as f32, self.rank as f32],
            }
        })
    }
}
pub struct Prepared {
    pub records: Vec<Leaf>,
}
impl Prepared {
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.records.capacity() * std::mem::size_of::<Leaf>()
    }
    pub fn leaves(&self) -> usize {
        self.records.len()
    }
    pub fn vertex_bytes(&self) -> usize {
        self.records.len() * PER_LEAF * 64
    }
}
pub struct Builder {
    out: Prepared,
    trees: Vec<Tree>,
    tree: usize,
    at: usize,
    eye: [f64; 2],
    #[cfg(test)]
    baseline: Vec<Vertex>,
}
impl Builder {
    pub fn new(mut trees: Vec<Tree>, eye: [f64; 2]) -> Result<Self> {
        ensure!(
            eye.iter().all(|n| n.is_finite())
                && trees.iter().all(|t| t.point.iter().all(|n| n.is_finite())
                    && t.radius.is_finite()
                    && t.radius >= 0.3
                    && t.radius <= 7.
                    && t.distance.is_finite()),
            "litter actual Source trees/eye"
        );
        trees.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.seed.cmp(&b.seed)));
        let mut records = Vec::new();
        records.try_reserve_exact(LEAVES)?;
        ensure!(records.capacity() == LEAVES, "litter exact Source capacity");
        Ok(Self {
            out: Prepared { records },
            trees,
            tree: 0,
            at: 0,
            eye,
            #[cfg(test)]
            baseline: Vec::new(),
        })
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.out.records.capacity() * std::mem::size_of::<Leaf>()
            + self.trees.capacity() * std::mem::size_of::<Tree>()
    }
    pub fn step(&mut self, g: &mut impl Ground, attempts: usize) -> Result<bool> {
        for _ in 0..attempts {
            if self.out.leaves() == LEAVES || self.tree == self.trees.len() {
                return Ok(true);
            }
            let t = self.trees[self.tree];
            let all = (std::f64::consts::PI * (t.radius * t.radius) * 32.)
                .ceil()
                .min(1400.) as usize;
            if self.at == all {
                self.tree += 1;
                self.at = 0;
                continue;
            }
            self.leaf(g, t)?;
            self.at += 1;
        }
        Ok(self.out.leaves() == LEAVES || self.tree == self.trees.len())
    }
    fn leaf(&mut self, g: &mut impl Ground, t: Tree) -> Result<()> {
        let mut r = Random(t.seed ^ ((self.at + 1) as u32).wrapping_mul(2246822519));
        let angle = r.next() * std::f64::consts::TAU;
        let radial = r.next().sqrt() * 1.15;
        let p = [
            t.point[0] + angle.cos() * radial * t.radius,
            t.point[1] + angle.sin() * radial * t.radius,
        ];
        if r.next() < radial * radial * 0.5
            || crate::source_math::hypot2(p[0] - self.eye[0], p[1] - self.eye[1]) > REACH + 3.
            || !g.open(p)?
        {
            return Ok(());
        }
        let Some(h) = g.height(p)? else {
            return Ok(());
        };
        let h = finite(h)?;
        let mut across = [None; 4];
        for (i, q) in [
            [p[0] - 0.2, p[1]],
            [p[0] + 0.2, p[1]],
            [p[0], p[1] - 0.2],
            [p[0], p[1] + 0.2],
        ]
        .into_iter()
        .enumerate()
        {
            across[i] = g.height(q)?;
        }
        if across.iter().any(Option::is_none) {
            return Ok(());
        }
        let across = across.map(Option::unwrap);
        for z in across {
            finite(z)?;
        }
        if across.iter().any(|z| (*z - h).abs() > 0.08)
            || (across[0] + across[1] - 2. * h).abs() > 0.035
            || (across[2] + across[3] - 2. * h).abs() > 0.035
        {
            return Ok(());
        }
        let turn = r.next() * std::f64::consts::TAU;
        let size = 0.085 + r.next() * 0.085;
        let cs = turn.cos();
        let sn = turn.sin();
        let lobed = r.next() < 0.45;
        let tone = r.next();
        let rank = r.next();
        let curl = 0.003 + r.next() * 0.012;
        let rgb = [
            [164, 122, 50],
            [184, 149, 56],
            [134, 83, 45],
            [177, 99, 44],
            [112, 88, 59],
        ][(r.next() * 5.).floor() as usize]
            .map(linear);
        let shape = if lobed { MAPLE } else { HEART };
        let mut corners = [[0.; 3]; PER_LEAF];
        let mut heights = [None; PER_LEAF];
        for i in 0..PER_LEAF {
            let (u, v, z) = if i == 0 {
                (0., 0., 0.006 + curl * 0.35)
            } else {
                let q = shape[i - 1];
                (q[0], q[1], curl * (0.3 + q[0].abs() * 1.8) + 0.002)
            };
            let dx = (u * cs - v * sn) * size;
            let dy = (u * sn + v * cs) * size;
            let height = g.height([p[0] + dx, p[1] + dy])?;
            heights[i] = height;
            corners[i] = [dx, z, -dy];
        }
        if heights.iter().any(Option::is_none) {
            return Ok(());
        }
        let heights = heights.map(Option::unwrap);
        for i in 0..PER_LEAF {
            finite(heights[i])?;
            corners[i][1] += heights[i] - h;
        }
        // Source maps every vertex height before its short-circuit open test.
        for i in 0..PER_LEAF {
            if (heights[i] - h).abs() > 0.06
                || !g.open([p[0] + corners[i][0], p[1] - corners[i][2]])?
            {
                return Ok(());
            }
        }
        #[cfg(test)]
        {
            let mut normals = [DVec3::ZERO; PER_LEAF];
            let shape = if lobed { MAPLE } else { HEART };
            let mut uvs = [[0.; 2]; PER_LEAF];
            let mut zs = [0.; PER_LEAF];
            for i in 0..PER_LEAF {
                let (u, v, z) = if i == 0 {
                    (0., 0., 0.006 + curl * 0.35)
                } else {
                    let q = shape[i - 1];
                    (q[0], q[1], curl * (0.3 + q[0].abs() * 1.8) + 0.002)
                };
                uvs[i] = [u, v];
                zs[i] = z;
            }
            for j in 0..RIM {
                let ids = [0, 1 + (j + 1) % RIM, 1 + j];
                let [a, b, c] = ids;
                let vector = |i: usize| {
                    DVec3::new(
                        corners[i][0] - corners[a][0],
                        heights[i] + zs[i] - heights[a] - zs[a],
                        corners[i][2] - corners[a][2],
                    )
                };
                let normal = vector(b).cross(vector(c));
                for i in ids {
                    normals[i] += normal;
                }
            }
            for i in 0..PER_LEAF {
                let n = normals[i].normalize_or_zero();
                self.baseline.push(Vertex {
                    centre: [p[0] as f32, (h + 0.006) as f32, -p[1] as f32],
                    corner: corners[i].map(|n| n as f32),
                    normal: n.to_array().map(|n| n as f32),
                    uv: uvs[i].map(|n| n as f32),
                    colour: rgb,
                    leaf: [tone as f32, rank as f32],
                });
            }
        }
        self.out.records.push(Leaf {
            point: p,
            height: h,
            turn,
            size,
            curl,
            tone,
            rank,
            colour: rgb,
            lobed,
            heights,
        });
        Ok(())
    }
    pub fn finish(self) -> Result<Prepared> {
        ensure!(
            self.out.leaves() == LEAVES || self.tree == self.trees.len(),
            "litter candidate incomplete"
        );
        #[cfg(test)]
        {
            let expanded: Vec<_> = self.out.records.iter().flat_map(Leaf::vertices).collect();
            assert_eq!(
                bytemuck::cast_slice::<_, u8>(&expanded),
                bytemuck::cast_slice::<_, u8>(&self.baseline),
                "compact litter changed Source vertex bytes/order"
            );
        }
        Ok(self.out)
    }
}
fn linear(n: u8) -> f32 {
    let x = f64::from(n) / 255.;
    if x <= 0.04045 {
        (x / 12.92) as f32
    } else {
        ((x + 0.055) / 1.055).powf(2.4) as f32
    }
}
pub fn indices() -> Result<Vec<u16>> {
    let mut out = Vec::new();
    out.try_reserve_exact(INDICES)?;
    ensure!(
        out.capacity() == INDICES,
        "litter exact shared index capacity"
    );
    for i in 0..LEAVES {
        for j in 0..RIM {
            let first = i * PER_LEAF;
            out.extend([
                first as u16,
                (first + 1 + (j + 1) % RIM) as u16,
                (first + 1 + j) as u16,
            ]);
        }
    }
    Ok(out)
}
