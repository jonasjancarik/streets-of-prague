//! Authentic Source6m grass cells, private per-cell cosmetic stream.
use super::Ground;
use crate::ground_relief::weeds::{Stand, Weed};
use anyhow::{Result, ensure};
pub const CELL: f64 = 6.;
pub const REACH: f64 = 24.;
pub const FORGET: f64 = 40.;
pub const CARDS: usize = 36 * 34;
/// Weeds in the paving and long grass, on top of the lawn's own cards while a cell is built.
const WEEDS: usize = 320;
pub const VERTICES: usize = CARDS * 4;
pub const INDICES: usize = CARDS * 6;
// A retained cell centre lies in the80m forget square: at most15 by15 centres.
pub const CELLS: usize = 225;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub centre: [f32; 3],
    pub corner: [f32; 3],
    pub uv: [f32; 2],
    pub blade: [f32; 3],
    pub lie: [f32; 2],
}
const _: () = assert!(std::mem::size_of::<Vertex>() == 52 && VERTICES <= u16::MAX as usize);
pub const GEOMETRY_BYTES: usize = VERTICES * 52 + INDICES * 2;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct Cell(pub i32, pub i32);
impl Cell {
    pub fn at(p: [f64; 2]) -> Result<Self> {
        let q = p.map(|n| (n / CELL).floor());
        ensure!(
            q.iter()
                .all(|n| n.is_finite() && *n >= f64::from(i32::MIN) && *n <= f64::from(i32::MAX)),
            "street grass cell coordinate"
        );
        Ok(Self(q[0] as i32, q[1] as i32))
    }
    pub fn centre(self) -> [f64; 2] {
        [
            (f64::from(self.0) + 0.5) * CELL,
            (f64::from(self.1) + 0.5) * CELL,
        ]
    }
    pub fn distance(self, eye: [f64; 2]) -> f64 {
        let p = self.centre();
        (p[0] - eye[0]).hypot(p[1] - eye[1])
    }
}
/// Lossless retained Source card: repeated centre/blade and fixed quad UVs
/// are shared. The four final f32 corners preserve every cast exactly.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub centre: [f32; 3],
    pub corners: [[f32; 3]; 4],
    pub root: f32,
    pub us: [f32; 2],
    pub blade: [f32; 3],
    pub lie: [f32; 2],
}
const _: () = assert!(std::mem::size_of::<Card>() == 92);
impl Card {
    pub fn vertices(&self) -> [Vertex; 4] {
        std::array::from_fn(|i| Vertex {
            centre: self.centre,
            corner: self.corners[i],
            uv: [
                self.us[usize::from(i == 1 || i == 2)],
                if i >= 2 { 1. } else { self.root },
            ],
            blade: self.blade,
            lie: self.lie,
        })
    }
}
pub const RECIPE_BYTES: usize = CARDS * std::mem::size_of::<Card>();
pub struct Prepared {
    pub cell: Cell,
    pub cards: Vec<Card>,
}
impl Prepared {
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.cards.capacity() * std::mem::size_of::<Card>()
    }
    pub fn vertex_bytes(&self) -> usize {
        self.cards.len() * 4 * 52
    }
    pub fn index_bytes(&self) -> usize {
        self.cards.len() * 6 * 2
    }
}
/// A straight stretch of a garden wall or of a fence's foot.
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub half: f64,
}
impl Wall {
    pub fn distance(&self, p: [f64; 2]) -> f64 {
        let d = [self.b[0] - self.a[0], self.b[1] - self.a[1]];
        let q = [p[0] - self.a[0], p[1] - self.a[1]];
        let t = ((q[0] * d[0] + q[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-12)).clamp(0., 1.);
        (q[0] - d[0] * t).hypot(q[1] - d[1] * t)
    }
    /// Whether any part of a card would stick out of it.
    fn holds(&self, c: &Card) -> bool {
        c.corners.iter().any(|k| self.distance([f64::from(c.centre[0] + k[0]), -f64::from(c.centre[2] + k[2])]) < self.half + 0.01)
    }
}
pub struct Builder {
    out: Prepared,
    seed: u32,
    at: usize,
    shift: usize,
    levels: [f64; 36],
    sampled: usize,
    weeds: Vec<Card>,
    planted: bool,
    #[cfg(test)]
    baseline: Vec<Vertex>,
}
impl Builder {
    pub const fn bytes() -> usize {
        RECIPE_BYTES + WEEDS * (std::mem::size_of::<Card>() + std::mem::size_of::<Weed>()) + std::mem::size_of::<Self>()
    }
    pub fn new(cell: Cell) -> Result<Self> {
        let mut cards = Vec::new();
        cards.try_reserve_exact(CARDS)?;
        ensure!(
            cards.capacity() == CARDS,
            "street grass exact candidate capacity"
        );
        Ok(Self {
            out: Prepared { cell, cards },
            seed: (cell.0 as u32).wrapping_mul(73856093) ^ (cell.1 as u32).wrapping_mul(19349663),
            at: 0,
            shift: 0,
            levels: [0.; 36],
            sampled: 0,
            weeds: Vec::new(),
            planted: false,
            #[cfg(test)]
            baseline: Vec::new(),
        }
        .nonzero())
    }
    fn nonzero(mut self) -> Self {
        if self.seed == 0 {
            self.seed = 1;
        }
        self.shift = (self.rand() * CARDS as f64) as usize;
        self
    }
    fn rand(&mut self) -> f64 {
        self.seed = (self.seed ^ (self.seed >> 15))
            .wrapping_mul(2246822519)
            .wrapping_add(0x9e3779b9);
        f64::from(self.seed >> 8) / 16777216.
    }
    /// A fixed number of Source attempts, called only in the actual render
    /// preparation phase. Unknown floor restores this attempt's cosmetic stream.
    pub fn step(&mut self, g: &mut impl Ground, attempts: usize) -> Result<bool> {
        // Keep completed samples on a pending indexed floor, before any candidate draws.
        while self.sampled < 36 {
            let k = self.sampled;
            let x = f64::from(self.out.cell.0) * CELL + ((k % 6) as f64 - 1.) * 2.;
            let y = f64::from(self.out.cell.1) * CELL + ((k / 6) as f64 - 1.) * 2.;
            self.levels[k] = g.height([x, y])?.unwrap_or(f64::NAN);
            self.sampled += 1;
        }
        for _ in 0..attempts {
            if self.at == CARDS {
                return self.weeds(g);
            }
            let before = self.seed;
            if let Err(e) = self.card(g) {
                self.seed = before;
                return Err(e);
            }
            self.at += 1;
        }
        Ok(false)
    }
    /// Tufts of three to five cards leaning out of their joint. Starts over
    /// when a floor is still pending; every choice hangs on the place alone.
    fn weeds(&mut self, g: &mut impl Ground) -> Result<bool> {
        if self.planted {
            return Ok(true);
        }
        self.weeds.clear();
        let mut spots = Vec::new();
        g.weeds(self.out.cell, &mut spots)?;
        if !spots.is_empty() {
            self.weeds.try_reserve_exact(WEEDS)?;
        }
        for w in spots {
            let ([x, y], [ax, ay]) = (w.at.map(f64::from), w.away.map(f64::from));
            // Joints and fences look ahead for the lawn, an edge has it behind.
            let ahead = |s: f64| [x + ax * s, y + ay * s];
            match w.stand() {
                Stand::Joint(size) => {
                    let long = g.grass(ahead(0.4))?;
                    self.tuft(g, [x, y], [ax, ay], f64::from(size), long)?;
                }
                Stand::Edge(size) => {
                    if g.grass(ahead(-0.25))? {
                        self.tuft(g, [x, y], [ax, ay], f64::from(size) * 0.7, true)?;
                    }
                }
                Stand::Fence(size) => {
                    if g.grass(ahead(0.3))? {
                        self.tuft(g, [x, y], [ax, ay], f64::from(size), true)?;
                    }
                }
                Stand::Trunk(r) => {
                    let r = f64::from(r);
                    let count = 4 + (r * 16.) as usize;
                    for k in 0..count {
                        let own = hash(x * 7. + k as f64, y * 7., 31.);
                        let (sin, cos) = ((k as f64 + 0.8 * own) / count as f64 * std::f64::consts::TAU).sin_cos();
                        if own > 0.2 && g.grass([x + cos * (r + 0.4), y + sin * (r + 0.4)])? {
                            self.tuft(g, [x + cos * r, y + sin * r], [cos, sin], own * 0.8, true)?;
                        }
                    }
                }
            }
        }
        // A plot's lawn is mapped up to the middle of its wall.
        let mut walls = Vec::new();
        g.walls(self.out.cell, &mut walls)?;
        if !walls.is_empty() {
            self.out.cards.retain(|c| !walls.iter().any(|w| w.holds(c)));
            #[cfg(test)]
            {
                self.baseline = self.out.cards.iter().flat_map(Card::vertices).collect();
            }
        }
        self.planted = true;
        Ok(true)
    }
    /// One tuft: a weed in the paving, or long grass of the lawn.
    fn tuft(&mut self, g: &mut impl Ground, [x, y]: [f64; 2], [ax, ay]: [f64; 2], size: f64, long: bool) -> Result<()> {
        // A little out from the joint, clear of the kerb's own height.
        let out = if long { 0. } else { 0.12 };
        let Some(h) = g.height([x + ax * out, y + ay * out])? else { return Ok(()) };
        let random = |k: f64| hash((x * 50.).round(), (y * 50.).round(), 20. + k);
        let cards = 3 + (random(0.) * 2. + size * 1.4) as usize;
        if self.weeds.len() + cards > WEEDS {
            return Ok(());
        }
        let tone = random(1.);
        let (wide, tall) = if long { (0.11 + 0.1 * size, 0.14 + 0.2 * size) } else { (0.05 + 0.08 * size, 0.018 + 0.085 * size) };
        for i in 0..cards {
            let random = |k: usize| random((2 + i * 9 + k) as f64);
            let (sin, cos) = ((i as f64 + random(0)) / cards as f64 * std::f64::consts::PI).sin_cos();
            let wide = wide * (0.75 + 0.5 * random(1));
            let tall = tall * (0.6 + 0.7 * random(2));
            let (dx, dy) = (cos * wide / 2., sin * wide / 2.);
            let lean = (0.3 + 0.9 * random(3)) * tall * if long { 0.6 } else { 1. };
            let stray = (random(4) - 0.5) * 0.7 * tall;
            let (tx, ty) = (ax * lean - ay * stray, ay * lean + ax * stray);
            let u = random(5) as f32;
            // Two more than any lawn's tone: street_vegetation.wgsl colours weeds by it.
            let shade = tone * 0.7 + 0.3 * random(6) + if long { 0. } else { 2. };
            self.weeds.push(Card {
                centre: [x as f32, h as f32, -y as f32],
                corners: std::array::from_fn(|k| {
                    let side = if k == 1 || k == 2 { 1. } else { -1. };
                    let up = if k > 1 { 1. } else { 0. };
                    let spread = side * (1. + up * 0.25);
                    [
                        (spread * dx + up * tx) as f32,
                        (up * tall - 0.008) as f32,
                        (-(spread * dy + up * ty)) as f32,
                    ]
                }),
                us: [u, u + (wide / 0.55) as f32],
                blade: [shade as f32, (0.12 + 0.45 * random(7)) as f32, tall as f32],
                lie: [0.; 2],
                root: 0.08,
            });
        }
        Ok(())
    }
    fn slope(&self, x: f64, y: f64, delta: usize) -> f32 {
        let [cx, cy] = self.out.cell.centre();
        let u = ((x - cx + 3.) / 2.).clamp(0., 2.999);
        let v = ((y - cy + 3.) / 2.).clamp(0., 2.999);
        let start = 7 + u as usize + 6 * (v as usize);
        let rise = |k: usize| {
            let d = (self.levels[k + delta] - self.levels[k - delta]) / 4.;
            if d.is_finite() {
                d.clamp(-1.5, 1.5)
            } else {
                0.
            }
        };
        let row = |k| rise(k) * (1. - u.fract()) + rise(k + 1) * u.fract();
        (row(start) * (1. - v.fract()) + row(start + 6) * v.fract()) as f32
    }
    fn card(&mut self, g: &mut impl Ground) -> Result<()> {
        let slot = (self.shift + 461 * self.at) % CARDS;
        let x = (f64::from(self.out.cell.0)
            + ((slot % 36) as f64 + 0.08 + 0.84 * self.rand()) / 36.)
            * CELL;
        let y = (f64::from(self.out.cell.1)
            + ((slot / 36) as f64 + 0.08 + 0.84 * self.rand()) / 34.)
            * CELL;
        // Keep the exact random stream even when the centre is paved.
        let angle = self.rand();
        let width = self.rand();
        let weight = self.rand();
        if !g.grass([x, y])? {
            return Ok(());
        }
        // In a wood it grows in loose patches, where some light comes down.
        if g.wood([x, y])? && hash(x * 97., y * 97., 5.) > 0.06 + 0.9 * (patch(x, y, 2.7, 9.) - 0.45).max(0.) {
            return Ok(());
        }
        let (sin, cos) = (angle * std::f64::consts::PI).sin_cos();
        let wide = 0.05 + 0.07 * width;
        let rank = (self.at as f64 + weight) / CARDS as f64;
        let (mut dx, mut dy) = (cos * wide / 2., sin * wide / 2.);
        let mut verge = 1.;
        if !g.grass([x + dx, y + dy])? || !g.grass([x - dx, y - dy])? {
            if self.rand() > 0.47 {
                return Ok(());
            }
            dx *= 0.45;
            dy *= 0.45;
            if !g.grass([x + dx, y + dy])? || !g.grass([x - dx, y - dy])? {
                return Ok(());
            }
            verge = 0.54;
        } else {
            let margin = 0.17 + self.rand() * 0.23;
            if !g.grass([x - sin * margin, y + cos * margin])?
                || !g.grass([x + sin * margin, y - cos * margin])?
            {
                verge = 0.58 + 0.28 * self.rand();
            }
        }
        let (Some(a), Some(b)) = (g.height([x - dx, y - dy])?, g.height([x + dx, y + dy])?) else {
            return Ok(());
        };
        if !(a + b).is_finite() || (a - b).abs() > 1.58 * dx.hypot(dy) {
            return Ok(());
        }
        let h = (a + b) / 2.;
        let growth = patch(x, y, 4.65, 3.);
        let clump = patch(x, y, 0.83, 6.);
        let short = self.rand() < 0.4;
        let tall = (0.106 + 0.038 * growth.powi(2) + 0.026 * clump.powi(2))
            * (0.75 + 0.5 * self.rand())
            * verge;
        let tone = 0.65 * self.rand() + 0.35 * clump;
        let lean = (self.rand() - 0.5) * (if short { 2.2 } else { 1.2 }) * tall;
        let fan = (self.rand() - 0.5) * 0.4 * tall;
        // A tuft: narrow at the root, its blades lying every way.
        let spread = (if short { 2.1 } else { 1.5 }) + self.rand() * 0.6;
        let skew = (self.rand() - 0.5) * 0.6;
        let u0 = self.rand();
        let across = 0.06 + 0.9 * wide / 0.55;
        let root = 0.061 + 0.118 * self.rand();
        let lie = [self.slope(x, y, 1), self.slope(x, y, 6)];
        let mut corners = [[0.; 3]; 4];
        let centre = [x as f32, h as f32, -y as f32];
        let blade = [tone as f32, rank as f32, tall as f32];
        for (k, corner) in corners.iter_mut().enumerate() {
            let side = if k == 1 || k == 2 { 1. } else { -1. };
            let up = k > 1;
            let span = if up { side * spread + skew } else { side };
            let tip = if up { lean + side * fan } else { 0. };
            let height = if up { tall * (1. + side * skew * 0.5) } else { 0. };
            *corner = [
                (span * dx - sin * tip) as f32,
                ((if side < 0. { a } else { b }) - h - 0.012 + height) as f32,
                (-span * dy - cos * tip) as f32,
            ];
            #[cfg(test)]
            self.baseline.push(Vertex {
                centre,
                corner: *corner,
                uv: [
                    (u0 + if side > 0. { across } else { 0. }) as f32,
                    if up { 1. } else { root as f32 },
                ],
                blade,
                lie,
            });
        }
        self.out.cards.push(Card {
            centre,
            corners,
            us: [u0 as f32, (u0 + across) as f32],
            blade,
            lie,
            root: root as f32,
        });
        Ok(())
    }
    pub fn finish(mut self) -> Result<Prepared> {
        ensure!(self.at == CARDS && self.planted, "street grass candidate incomplete");
        #[cfg(test)]
        {
            let expanded: Vec<_> = self.out.cards.iter().flat_map(Card::vertices).collect();
            assert_eq!(
                bytemuck::cast_slice::<_, u8>(&expanded),
                bytemuck::cast_slice::<_, u8>(&self.baseline),
                "compact grass changed Source vertex bytes/order"
            );
        }
        if !self.weeds.is_empty() {
            let cards = &mut self.out.cards;
            if cards.is_empty() {
                self.weeds.shrink_to_fit();
                *cards = self.weeds;
            } else {
                cards.truncate(CARDS - self.weeds.len());
                cards.append(&mut self.weeds);
            }
            // `elements` draws a prefix by rank.
            cards.sort_unstable_by(|a, b| a.blade[1].total_cmp(&b.blade[1]));
        }
        Ok(self.out)
    }
}
fn hash(x: f64, y: f64, salt: f64) -> f64 {
    let n = (x * 127.1 + y * 311.7 + salt * 74.7).sin() * 43758.5453;
    n - n.floor()
}
fn patch(x: f64, y: f64, spacing: f64, salt: f64) -> f64 {
    let i = (x / spacing).floor();
    let j = (y / spacing).floor();
    let fx = x / spacing - i;
    let fy = y / spacing - j;
    let (a, b, c, d) = (
        hash(i, j, salt),
        hash(i + 1., j, salt),
        hash(i, j + 1., salt),
        hash(i + 1., j + 1., salt),
    );
    a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy
}

/// Conservative lower bound to the nearest centre, as in map/lawn.ts.
pub fn elements(distance: f64, ranks: &[f32]) -> u32 {
    let nearest = distance - CELL * std::f64::consts::FRAC_1_SQRT_2 - 0.01;
    let n = ranks.partition_point(|rank| {
        let t = ((0.85 - f64::from(*rank)) / 0.7).clamp(0., 1.);
        5. + (REACH - 5.) * t * t * (3. - 2. * t) >= nearest
    });
    n as u32 * 6
}
