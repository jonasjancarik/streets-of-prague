//! Authentic Source6m grass cells, private per-cell cosmetic stream.
use super::{Ground, finite};
use anyhow::{Result, ensure};
pub const CELL: f64 = 6.;
pub const REACH: f64 = 24.;
pub const FORGET: f64 = 40.;
pub const CARDS: usize = 1656;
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
}
const _: () = assert!(std::mem::size_of::<Vertex>() == 44 && VERTICES <= u16::MAX as usize);
pub const GEOMETRY_BYTES: usize = VERTICES * 44 + INDICES * 2;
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
    pub us: [f32; 2],
    pub blade: [f32; 3],
}
const _: () = assert!(std::mem::size_of::<Card>() == 80);
impl Card {
    pub fn vertices(&self) -> [Vertex; 4] {
        std::array::from_fn(|i| Vertex {
            centre: self.centre,
            corner: self.corners[i],
            uv: [
                self.us[usize::from(i == 1 || i == 2)],
                if i >= 2 { 1. } else { 0. },
            ],
            blade: self.blade,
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
        self.cards.len() * 4 * 44
    }
    pub fn index_bytes(&self) -> usize {
        self.cards.len() * 6 * 2
    }
}
pub struct Builder {
    out: Prepared,
    seed: u32,
    at: usize,
    #[cfg(test)]
    baseline: Vec<Vertex>,
}
impl Builder {
    pub const fn bytes() -> usize {
        RECIPE_BYTES + std::mem::size_of::<Self>()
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
            #[cfg(test)]
            baseline: Vec::new(),
        }
        .nonzero())
    }
    fn nonzero(mut self) -> Self {
        if self.seed == 0 {
            self.seed = 1;
        }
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
        for _ in 0..attempts {
            if self.at == CARDS {
                return Ok(true);
            }
            let before = self.seed;
            if let Err(e) = self.card(g) {
                self.seed = before;
                return Err(e);
            }
            self.at += 1;
        }
        Ok(self.at == CARDS)
    }
    fn card(&mut self, g: &mut impl Ground) -> Result<()> {
        let x = (f64::from(self.out.cell.0) + self.rand()) * CELL;
        let y = (f64::from(self.out.cell.1) + self.rand()) * CELL;
        let turn = self.rand() * std::f64::consts::PI;
        let wide = 0.22 + 0.2 * self.rand();
        let tone = self.rand();
        let rank = self.rand();
        let u0 = self.rand();
        let dx = turn.cos() * wide / 2.;
        let dy = turn.sin() * wide / 2.;
        if !g.grass([x, y])? || !g.grass([x + dx, y + dy])? || !g.grass([x - dx, y - dy])? {
            return Ok(());
        }
        let tall = length_at(x, y) * (0.75 + 0.5 * self.rand());
        let Some(za) = g.height([x - dx, y - dy])? else {
            return Ok(());
        };
        let za = finite(za)?;
        let Some(zb) = g.height([x + dx, y + dy])? else {
            return Ok(());
        };
        let zb = finite(zb)?;
        let zm = (za + zb) / 2.;
        let lean = (if self.rand() < 0.5 { -1. } else { 1. }) * (0.2 + 0.45 * self.rand()) * tall;
        let mut corners = [[0.; 3]; 4];
        for (i, (side, up)) in [(-1., 0.), (1., 0.), (1., 1.), (-1., 1.)]
            .into_iter()
            .enumerate()
        {
            corners[i] = [
                (side * dx - up * turn.sin() * lean) as f32,
                ((if side < 0. { za } else { zb }) - zm - 0.015 + up * tall) as f32,
                -(side * dy + up * turn.cos() * lean) as f32,
            ];
        }
        #[cfg(test)]
        for (side, up) in [(-1., 0.), (1., 0.), (1., 1.), (-1., 1.)] {
            self.baseline.push(Vertex {
                centre: [x as f32, zm as f32, -y as f32],
                corner: [
                    (side * dx - up * turn.sin() * lean) as f32,
                    ((if side < 0. { za } else { zb }) - zm - 0.015 + up * tall) as f32,
                    -(side * dy + up * turn.cos() * lean) as f32,
                ],
                uv: [
                    (u0 + if side > 0. { wide / 0.55 } else { 0. }) as f32,
                    up as f32,
                ],
                blade: [tone as f32, rank as f32, tall as f32],
            });
        }
        self.out.cards.push(Card {
            centre: [x as f32, zm as f32, -y as f32],
            corners,
            us: [u0 as f32, (u0 + wide / 0.55) as f32],
            blade: [tone as f32, rank as f32, tall as f32],
        });
        Ok(())
    }
    pub fn finish(self) -> Result<Prepared> {
        ensure!(self.at == CARDS, "street grass candidate incomplete");
        #[cfg(test)]
        {
            let expanded: Vec<_> = self.out.cards.iter().flat_map(Card::vertices).collect();
            assert_eq!(
                bytemuck::cast_slice::<_, u8>(&expanded),
                bytemuck::cast_slice::<_, u8>(&self.baseline),
                "compact grass changed Source vertex bytes/order"
            );
        }
        Ok(self.out)
    }
}
fn hash(x: f64, y: f64, salt: f64) -> f64 {
    let n = (x * 127.1 + y * 311.7 + salt * 74.7).sin() * 43758.5453;
    n - n.floor()
}
fn length_at(x: f64, y: f64) -> f64 {
    let i = (x / 9.).floor();
    let j = (y / 9.).floor();
    let fx = x / 9. - i;
    let fy = y / 9. - j;
    let (a, b, c, d) = (
        hash(i, j, 3.),
        hash(i + 1., j, 3.),
        hash(i, j + 1., 3.),
        hash(i + 1., j + 1., 3.),
    );
    let k = a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy;
    0.14 + 0.2 * (k - 0.45).max(0.) / 0.55
}
