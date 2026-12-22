//! Source lamps.ts bounded block/pick representation. No actors or motion live here.
use anyhow::{Result, ensure};
use std::mem::size_of;

pub const BLOCKS: usize = 1024;
pub const POOLS: usize = 6000;
pub const PICKS: usize = 12;
pub const CELL: f64 = 12.;
pub const BANK_HEAP_BYTES: usize = BLOCKS * (size_of::<Block>() + size_of::<CellEntry>());

/// Source carData's two RGBA rows, in render x/z axes. Signed halves preserve
/// CAR_SHAPED, PERSON_SHAPED and the two-wheeler frame policy exactly.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Block {
    pub at: [f32; 4],
    pub shape: [f32; 4],
}
const _: () = assert!(size_of::<Block>() == 32);
impl Block {
    pub fn from_source(
        point: [f64; 2],
        heading: f64,
        halves: [f64; 2],
        ground: f64,
        tall: f64,
    ) -> Result<Self> {
        ensure!(
            point
                .into_iter()
                .chain(halves)
                .chain([heading, ground, tall])
                .all(f64::is_finite)
                && halves.into_iter().all(|v| v != 0. && v.abs() <= 32.)
                && tall > 0.
                && tall <= 20.,
            "Source lamplight block inputs"
        );
        let out = Self {
            at: [
                point[0] as f32,
                -point[1] as f32,
                heading.cos() as f32,
                -heading.sin() as f32,
            ],
            shape: [
                halves[0] as f32,
                halves[1] as f32,
                (ground + tall) as f32,
                ground as f32,
            ],
        };
        ensure!(
            out.at.into_iter().chain(out.shape).all(f32::is_finite),
            "Source lamplight block f32"
        );
        Ok(out)
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Pick {
    pub ids: [i32; PICKS],
}
impl Default for Pick {
    fn default() -> Self {
        Self { ids: [-1; PICKS] }
    }
}
const _: () = assert!(size_of::<Pick>() == 48);

#[derive(Clone, Copy)]
struct CellEntry {
    cell: [i32; 2],
    ordinal: u32,
}
/// A fixed sorted equivalent of Source's 12 m Map grid. Original insertion
/// ordinals break equal distances, preserving Source pick order and ties.
pub struct Bank {
    blocks: Vec<Block>,
    grid: Vec<CellEntry>,
    pub truncated: usize,
}
impl Bank {
    pub fn new() -> Result<Self> {
        let mut blocks = Vec::new();
        blocks.try_reserve_exact(BLOCKS)?;
        let mut grid = Vec::new();
        grid.try_reserve_exact(BLOCKS)?;
        ensure!(
            blocks.capacity() == BLOCKS && grid.capacity() == BLOCKS,
            "Source lamplight exact capacities"
        );
        Ok(Self {
            blocks,
            grid,
            truncated: 0,
        })
    }
    pub fn clear(&mut self) {
        self.blocks.clear();
        self.grid.clear();
        self.truncated = 0;
    }
    /// False means the actual Source MAX_CARS truncation, not another actor cap.
    pub fn push(&mut self, source_point: [f64; 2], block: Block) -> Option<u32> {
        if self.blocks.len() == BLOCKS {
            self.truncated = self.truncated.saturating_add(1);
            return None;
        }
        let ordinal = self.blocks.len() as u32;
        self.blocks.push(block);
        self.grid.push(CellEntry {
            cell: source_point.map(|v| (v / CELL).floor() as i32),
            ordinal,
        });
        Some(ordinal)
    }
    pub fn finish(&mut self) {
        self.grid.sort_unstable_by_key(|e| (e.cell, e.ordinal));
    }
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.blocks.capacity() * size_of::<Block>()
            + self.grid.capacity() * size_of::<CellEntry>()
    }
    // Sorted by (x, y, input ordinal). The rectangle occupies one span
    // with gaps only in y. Keep the exact cell and tie order, including
    // duplicate coordinates, without a binary search for every empty cell.
    fn entries(&self, lo: [i32; 2], hi: [i32; 2]) -> impl Iterator<Item = &CellEntry> {
        let start = self.grid.partition_point(|e| e.cell < lo);
        self.grid[start..]
            .iter()
            .take_while(move |e| e.cell <= hi)
            .filter(move |e| (lo[1]..=hi[1]).contains(&e.cell[1]))
    }

    /// Source lamps.ts reach: same Float32 boxes and sorted12m cells, no
    /// nearest-N selection, terrain/support ray or second blocker owner.
    pub fn beam_reach(
        &self,
        point: [f64; 3],
        direction: [f64; 2],
        length: f64,
        own: Option<u32>,
    ) -> Result<f64> {
        ensure!(
            point
                .into_iter()
                .chain(direction)
                .chain([length])
                .all(f64::is_finite)
                && (0. ..=80.).contains(&length),
            "Source beam reach inputs"
        );
        let end = [
            point[0] + direction[0] * length,
            point[1] + direction[1] * length,
        ];
        let lo =
            std::array::from_fn::<_, 2, _>(|i| ((point[i].min(end[i]) - 6.) / CELL).floor() as i32);
        let hi =
            std::array::from_fn::<_, 2, _>(|i| ((point[i].max(end[i]) + 6.) / CELL).floor() as i32);
        let mut best = length;
        for e in self.entries(lo, hi) {
            let b = self.blocks[e.ordinal as usize];
            if own == Some(e.ordinal)
                || b.shape[1] < 0.6
                || f64::from(b.shape[3]) > point[2]
                || f64::from(b.shape[2]) < point[2]
            {
                continue;
            }
            let fx = f64::from(b.at[2]);
            let fy = -f64::from(b.at[3]);
            let ox = point[0] - f64::from(b.at[0]);
            let oy = point[1] + f64::from(b.at[1]);
            let u = ox * fx + oy * fy;
            let v = -ox * fy + oy * fx;
            let du = direction[0] * fx + direction[1] * fy;
            let dv = -direction[0] * fy + direction[1] * fx;
            let mut t0 = 0f64;
            let mut t1 = best;
            for (p, d, h) in [
                (u, du, f64::from(b.shape[0].abs())),
                (v, dv, f64::from(b.shape[1])),
            ] {
                if d.abs() < 1e-6 {
                    if p.abs() > h {
                        t0 = f64::INFINITY;
                    }
                    continue;
                }
                let a = (-h - p) / d;
                let b = (h - p) / d;
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
            if t0 < t1 {
                best = t0;
            }
        }
        Ok(best)
    }
    pub fn pick(&self, point: [f64; 2], reach: f64, skip: Option<u32>, level: u8) -> Result<Pick> {
        ensure!(
            point.into_iter().chain([reach]).all(f64::is_finite)
                && (0. ..=80.).contains(&reach)
                && level <= 3,
            "Source lamplight pick inputs"
        );
        let mut out = Pick::default();
        if level == 0 {
            return Ok(out);
        }
        let most = if level == 3 { 12 } else { 8 };
        let mut distances = [0.; PICKS];
        let radius = reach + 3.;
        let lo = point.map(|v| ((v - radius) / CELL).floor() as i32);
        let hi = point.map(|v| ((v + radius) / CELL).floor() as i32);
        for e in self.entries(lo, hi) {
            if skip == Some(e.ordinal) {
                continue;
            }
            let b = self.blocks[e.ordinal as usize];
            let d = (f64::from(b.at[0]) - point[0]).hypot(-f64::from(b.at[1]) - point[1]);
            if d > reach + f64::from(b.shape[0].abs().max(b.shape[1].abs())) {
                continue;
            }
            let mut k = most - 1;
            if out.ids[k] >= 0 && distances[k] <= d {
                continue;
            }
            while k > 0 && (out.ids[k - 1] < 0 || distances[k - 1] > d) {
                out.ids[k] = out.ids[k - 1];
                distances[k] = distances[k - 1];
                k -= 1;
            }
            out.ids[k] = e.ordinal as i32;
            distances[k] = d;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rectangle_scan_matches_each_original_cell_in_order() {
        let mut bank = Bank::new().unwrap();
        assert_eq!(bank.entries([-1; 2], [1; 2]).count(), 0);
        for i in 0..BLOCKS as i32 {
            let at = [
                (i * 19 % 33 - 16) as f64 * CELL,
                (i * 3 % 17 - 8) as f64 * CELL,
            ];
            bank.push(at, Block::from_source(at, 0., [2., 0.8], 0., 1.5).unwrap());
        }
        bank.finish();
        for (lo, hi) in [
            ([-22, -9], [22, 9]),
            ([-6, 2], [-3, 5]),
            ([-1, -8], [-1, 8]),
            ([-9, -1], [1, -1]),
            ([0, 0], [0, 0]),
            ([15, 8], [32, 12]),
            ([17, -3], [18, 8]),
        ] {
            let mut reference = Vec::new();
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    let start = bank.grid.partition_point(|e| e.cell < [x, y]);
                    reference.extend(
                        bank.grid[start..]
                            .iter()
                            .take_while(|e| e.cell == [x, y])
                            .map(|e| e.ordinal),
                    );
                }
            }
            assert!(bank.entries(lo, hi).map(|e| e.ordinal).eq(reference));
        }
    }

    #[test]
    fn source_pick_order_own_exclusion_and_counted_truncation() {
        let mut bank = Bank::new().unwrap();
        for p in [[-1., 0.], [1., 0.], [0., 2.]] {
            bank.push(p, Block::from_source(p, 0., [-2., 0.8], 3., 1.5).unwrap());
        }
        bank.finish();
        assert_eq!(
            &bank.pick([0., 0.], 5., Some(2), 2).unwrap().ids[..3],
            &[0, 1, -1]
        );
        assert_eq!(bank.beam_reach([-5.,0.,4.],[1.,0.],16.,None).unwrap(),2.);
        assert_eq!(bank.beam_reach([-5.,0.,4.],[1.,0.],16.,Some(0)).unwrap(),4.);
        assert_eq!(bank.beam_reach([-5.,0.,9.],[1.,0.],16.,None).unwrap(),16.);
        let bytes = bank.retained_bytes();
        bank.clear();
        for _ in 0..BLOCKS + 3 {
            bank.push(
                [0., 0.],
                Block::from_source([0., 0.], 0., [0.15, -0.22], 0., 1.7).unwrap(),
            );
        }
        bank.finish();
        assert_eq!(bank.blocks().len(), BLOCKS);
        assert_eq!(bank.truncated, 3);
        assert_eq!(bytes, bank.retained_bytes());
        assert!(bank.pick([0., 0.], 81., None, 2).is_err());
        assert_eq!(bank.beam_reach([-5.,0.,1.],[1.,0.],16.,None).unwrap(),16.,"Source people/two-wheel signed-width boxes do not stop beams");
    }
}
