//! Source terraces.ts. Tables are visual scenery, never contact bodies.
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::f64::consts::TAU;

pub const MOST: usize = 320;
pub const CLOSE: usize = 24;
pub const MAX_FILE: usize = 128 * 1024;
const MAX_PLACES: usize = 4096;
const PER_PLACE: usize = 6;
pub const CPU_BYTES: usize = MAX_FILE
    + 2 * MAX_PLACES * size_of::<(f64, f64, u8)>()
    + MAX_PLACES * size_of::<Place>()
    + 2 * MAX_PLACES * size_of::<[f64;2]>() + 2 * size_of::<usize>()
    + size_of::<Terraces>()
    + MOST * 48;
const PALETTE: [u32; 12] = [
    0xe9e2d0, 0xe9e2d0, 0xded6c2, 0xf1efe8, 0x2f5a45, 0x2f5a45, 0x7a2630, 0x22355a, 0xc9762b,
    0xd8b545, 0x3d3f44, 0xb8322c,
];

pub trait Site {
    fn loaded(&self, x: f64, y: f64) -> bool;
    fn open(&self, x: f64, y: f64) -> bool;
    fn ground(&self, x: f64, y: f64) -> f64;
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Table {
    pub pose: [f32; 4],
    pub colour: u32,
    pub close: bool,
}
struct Place {
    x: f64,
    y: f64,
    kind: u8,
    laid: bool,
    count: usize,
    tables: [[f32; 4]; PER_PLACE],
}
impl Place {
    fn chance(&self, salt: usize) -> f64 {
        let v = (self.x * 12.9898 + self.y * 78.233 + salt as f64 * 37.719).sin() * 43758.5453;
        v - v.floor()
    }
    fn lay(&mut self, site: &impl Site) {
        self.laid = true;
        let room = |x: f64, y: f64, r: f64| {
            site.open(x, y)
                && site.open(x + r, y)
                && site.open(x - r, y)
                && site.open(x, y + r)
                && site.open(x, y - r)
        };
        // Original builder uses exactly 6.28, distinct from TAU.
        let phase = self.chance(1) * (628. / 100.);
        let mut at = None;
        'search: for r in 1..=12 {
            let n = (r * 5).max(8);
            for i in 0..n {
                let a = i as f64 / n as f64 * TAU + phase;
                let x = self.x + a.cos() * r as f64;
                let y = self.y + a.sin() * r as f64;
                if room(x, y, 1.5) {
                    at = Some((x, y));
                    break 'search;
                }
            }
        }
        let Some((x, y)) = at else { return };
        let (mut ox, mut oy) = (x - self.x, y - self.y);
        'wall: for half in 4..=10 {
            let r = half as f64 / 2.;
            for i in 0..16 {
                let a = i as f64 / 16. * TAU;
                if !site.open(x + a.cos() * r, y + a.sin() * r) {
                    ox = -a.cos();
                    oy = -a.sin();
                    break 'wall;
                }
            }
        }
        let l = ox.hypot(oy);
        let l = if l == 0. { 1. } else { l };
        let facing = oy.atan2(ox);
        let want = 2 + (self.chance(2) * (2. + self.kind as f64 * 1.5)).floor() as usize;
        for k in 0..want + 4 {
            let along = if k % 2 == 1 { 1. } else { -1. } * k.div_ceil(2) as f64 * 2.9;
            let tx = x - oy / l * along;
            let ty = y + ox / l * along;
            if room(tx, ty, 1.4) {
                let heading = facing + (self.chance(3 + k) - 0.5) * 0.25;
                self.tables[self.count] = [
                    tx as f32,
                    ty as f32,
                    site.ground(tx, ty) as f32,
                    heading as f32,
                ];
                self.count += 1;
                if self.count == want {
                    break;
                }
            }
        }
    }
}

/// Parking consults surveyed sites year-round, independently of table visibility.
#[derive(Clone, Default)]
pub struct Parking(std::sync::Arc<[[f64;2]]>);
impl Parking {
    pub fn near(&self,[x,y]:[f64;2])->bool{
        const D:f64=12.+2.9*2.;
        self.0.iter().any(|[a,b]|(a-x).abs()<D && (b-y).abs()<D && crate::source_math::hypot2(a-x,b-y)<D)
    }
}
#[derive(Default)]
pub struct Terraces {
    places: Vec<Place>,
    parking: Parking,
    wait: f64,
    reach: Option<f64>,
    tables: Vec<Table>,
}
impl Terraces {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        #[derive(Deserialize)]
        struct Data {
            terraces: Vec<(f64, f64, u8)>,
        }
        ensure!(bytes.len() <= MAX_FILE, "terrace catalogue size");
        let data: Data = serde_json::from_slice(bytes)?;
        ensure!(data.terraces.len() <= MAX_PLACES, "terrace place count");
        let mut places = Vec::new();
        places.try_reserve_exact(data.terraces.len())?;
        for (x, y, kind) in data.terraces {
            ensure!(
                kind <= 2
                    && x.is_finite()
                    && y.is_finite()
                    && x.abs() <= f32::MAX as f64
                    && y.abs() <= f32::MAX as f64,
                "terrace row"
            );
            places.push(Place {
                x,
                y,
                kind,
                laid: false,
                count: 0,
                tables: [[0.; 4]; PER_PLACE],
            });
        }
        let mut tables = Vec::new();
        tables.try_reserve_exact(MOST)?;
        Ok(Self {
            parking: Parking(places.iter().map(|p|[p.x,p.y]).collect()),
            places,
            tables,
            ..Self::default()
        })
    }
    pub fn parking(&self)->Parking{self.parking.clone()}
    pub fn places(&self) -> usize {
        self.places.len()
    }
    pub fn tables(&self) -> &[Table] {
        &self.tables
    }
    pub fn update(
        &mut self,
        dt: f64,
        at: [f64; 2],
        radius: f64,
        day: f64,
        detail: f64,
        site: &impl Site,
    ) {
        if !(100. ..=300.).contains(&day) || self.places.is_empty() {
            self.reach = None;
            self.tables.clear();
            return;
        }
        self.wait -= dt;
        if self.wait > 0. && self.reach == Some(detail) {
            return;
        }
        self.wait = 0.5;
        self.reach = Some(detail);
        self.tables.clear();
        let mut near = [(0., 0usize); MOST];
        let mut n = 0;
        for p in &mut self.places {
            if (p.x - at[0]).abs() > radius + 30. || (p.y - at[1]).abs() > radius + 30. {
                continue;
            }
            // Include later places in the layout cache even at the draw limit.
            if !p.laid && site.loaded(p.x, p.y) {
                p.lay(site);
            }
            if p.count == 0 || self.tables.len() == MOST {
                continue;
            }
            let colour = PALETTE[(p.chance(9) * PALETTE.len() as f64) as usize];
            for &pose in p.tables[..p.count].iter().take(MOST - self.tables.len()) {
                let d = (pose[0] as f64 - at[0]).powi(2) + (pose[1] as f64 - at[1]).powi(2);
                if d < detail * detail {
                    near[n] = (d, self.tables.len());
                    n += 1;
                }
                self.tables.push(Table {
                    pose,
                    colour,
                    close: false,
                });
            }
        }
        if n > CLOSE {
            near[..n].sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        }
        for &(_, i) in &near[..n.min(CLOSE)] {
            self.tables[i].close = true;
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub const BARE_VERTICES: u32 = 8340;
#[cfg(not(target_arch = "wasm32"))]
pub const MENU_VERTICES: u32 = 9882;
#[cfg(not(target_arch = "wasm32"))]
pub const SERVED_VERTICES: u32 = 12042;
#[cfg(not(target_arch = "wasm32"))]
pub const FRAME_BYTES: usize = SERVED_VERTICES as usize * 44;
#[cfg(not(target_arch = "wasm32"))]
pub const GEOMETRY_BYTES: usize = FRAME_BYTES + (240 + 390) * 36;

/// Run scripts/rust-generate-terraces.mjs to rebuild from the Three builders.
/// The full hash covers both the builder provenance and the vertex payload.
#[cfg(not(target_arch = "wasm32"))]
pub fn geometry() -> Result<Vec<u8>> {
    use std::io::Read;
    const RAW: &[u8] = include_bytes!("../../../assets/terraces-v1.bin.gz");
    const SIZE: usize = 553691;
    const HASH: [u8; 32] = [
        0x25, 0x31, 0x0e, 0x75, 0x9e, 0xb4, 0x83, 0x6c, 0x58, 0xfa, 0x38, 0xdd, 0xf7, 0x16,
        0xd1, 0x0f, 0x4e, 0xf7, 0x82, 0xd9, 0xea, 0xfd, 0xab, 0x45, 0x6a, 0x8b, 0xd6, 0x0f,
        0xf0, 0xcd, 0xbf, 0x41,
    ];
    let mut b = Vec::with_capacity(SIZE + 1);
    flate2::read::GzDecoder::new(RAW)
        .take((SIZE + 1) as u64)
        .read_to_end(&mut b)?;
    ensure!(
        b.len() == SIZE && crate::asset_hash::sha256(&b) == HASH && &b[..8] == b"SOPTERR1",
        "terrace authentic geometry"
    );
    let offset = 16 + u32::from_le_bytes(b[12..16].try_into()?) as usize;
    ensure!(offset + GEOMETRY_BYTES == SIZE, "terrace vertex layout");
    b.copy_within(offset.., 0);
    b.truncate(GEOMETRY_BYTES);
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn settings_fit_the_table_and_leave_the_canopy_unchanged() {
        let data = geometry().unwrap();
        let metadata: serde_json::Value =
            serde_json::from_str(include_str!("../../../assets/terraces-v1.json")).unwrap();
        assert_eq!(metadata["menu_end"], MENU_VERTICES);
        assert_eq!(metadata["counts"][0], SERVED_VERTICES);
        for (start, end) in [(BARE_VERTICES, MENU_VERTICES), (MENU_VERTICES, SERVED_VERTICES)] {
            let mut lowest = f32::INFINITY;
            for v in data[start as usize * 44..end as usize * 44].chunks_exact(44) {
                let read = |i: usize| f32::from_le_bytes(v[i..i + 4].try_into().unwrap());
                let (x, y, z) = (read(0), read(4), read(8));
                assert!((x - 0.48).abs() < 0.38 && z.abs() < 0.38);
                assert!(y < 0.97);
                lowest = lowest.min(y);
            }
            assert!((lowest - 0.765).abs() < 0.001);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn production_geometry_and_praha_rows() {
        let bytes = geometry().unwrap();
        assert_eq!(bytes.len(), GEOMETRY_BYTES);
        assert!(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .all(|b| f32::from_le_bytes(*b).is_finite())
        );
        if let Some(root) = std::env::var_os("SOP_NATIVE_PUBLIC_ROOT") {
            let raw =
                std::fs::read(std::path::PathBuf::from(root).join("data/praha_now/terraces.json"))
                    .unwrap();
            let city = Terraces::decode(&raw).unwrap();
            assert_eq!(city.places(), 1212);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn only_pavement_stalls_use_counter_cards() {
        let bank = market_geometry().unwrap();
        let mut offset = 48 + 512 * 1024 * 4;
        for (kind, count) in STALL_VERTICES.into_iter().enumerate() {
            let end = offset + 44 * count as usize;
            let mut cards = 0;
            for row in bank[offset..end].chunks_exact(44) {
                let v = std::array::from_fn::<_, 11, _>(|i| {
                    f32::from_le_bytes(row[4 * i..4 * i + 4].try_into().unwrap())
                });
                assert!(v.iter().all(|f| f.is_finite()));
                // Blank strip under the stall titles, above the shop atlas.
                if v[9] < 0.87 && (0.4..0.5).contains(&v[10]) {
                    assert!(v[0].abs() < 1.39 && (0.86..1.34).contains(&v[1]));
                    assert!((0.26..0.99).contains(&v[2]));
                    cards += 1;
                }
            }
            // Three two-triangle cards, plus a 24-segment dial at the grocers.
            let expected = match kind {
                4 | 7 => 18 + 72,
                5 | 6 => 18,
                _ => 0,
            };
            assert_eq!(cards, expected, "stall {kind}");
            offset = end;
        }
        assert_eq!(offset, bank.len());
    }

    struct Street(f64, bool);
    impl Site for Street {
        fn loaded(&self, _: f64, _: f64) -> bool {
            self.1
        }
        fn open(&self, x: f64, _: f64) -> bool {
            x > self.0 + 0.5
        }
        fn ground(&self, x: f64, y: f64) -> f64 {
            x + 2. * y
        }
    }
    #[test]
    fn source_lay_wall_row_headings_and_season() {
        let mut t =
            Terraces::decode(br#"{"terraces":[[5,7,0],[-100,212,1],[0.2,0.8,2]]}"#).unwrap();
        for (i, (x, y, count, first, last)) in [
            (
                5.,
                7.,
                2,
                [7.441318, 5.25645, 17.954218, 0.109088466],
                [7.441318, 8.15645, 23.754219, -0.04074324],
            ),
            (
                -100.,
                212.,
                5,
                [-97.301476, 210.6893, 324.07712, -0.436273],
                [-92.86234, 221.4063, 349.95026, -0.35870934],
            ),
            (
                0.2,
                0.8,
                4,
                [2.7700663, -0.74750113, 1.2750639, -0.42553332],
                [6.099412, 7.290251, 20.679914, -0.41094154],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let p = &mut t.places[i];
            assert_eq!((p.x, p.y), (x, y));
            p.lay(&Street(x, true));
            assert_eq!(p.count, count);
            for (a, b) in p.tables[0]
                .into_iter()
                .zip(first)
                .chain(p.tables[count - 1].into_iter().zip(last))
            {
                assert!((a - b).abs() <= 0.00004, "{a} {b}");
            }
        }
        for (day, count) in [(99., 0), (100., 11), (300., 11), (301., 0)] {
            t.update(0., [0., 0.], 300., day, 0., &Street(0., false));
            assert_eq!(t.tables.len(), count);
        }
    }
    #[test]
    fn loaded_once_and_stable_nearest_detail_selection() {
        let rows = (0..200).rev().map(|i| [i, 0, 2]).collect::<Vec<_>>();
        let mut t =
            Terraces::decode(&serde_json::to_vec(&serde_json::json!({"terraces":rows})).unwrap())
                .unwrap();
        t.update(0., [0.; 2], 300., 150., 300., &Street(-100., false));
        assert!(t.tables.is_empty());
        t.update(0.5, [0.; 2], 300., 150., 300., &Street(-100., true));
        assert_eq!(t.tables.len(), MOST);
        assert_eq!(t.tables.iter().filter(|x| x.close).count(), CLOSE);
        assert!(!t.tables[0].close);
        t.update(0., [0.; 2], 300., 150., 0., &Street(500., false));
        assert!(t.tables.iter().all(|x| !x.close));
        assert_eq!(t.tables.len(), MOST);
        assert!(Terraces::decode(br#"{"terraces":[[0,0,255]]}"#).is_err());
    }
}

#[cfg(not(target_arch="wasm32"))]
pub const MARKET_SIZE:usize=5_018_624;
#[cfg(not(target_arch="wasm32"))]
pub const STALL_VERTICES:[u32;12]=[456,456,456,456,8886,7902,9186,9582,6876,6876,7632,7632];
#[cfg(not(target_arch="wasm32"))]
pub fn market_geometry()->Result<Vec<u8>> {
    use std::io::Read;
    let mut b=Vec::new();
    b.try_reserve_exact(MARKET_SIZE+1)?;
    flate2::read::GzDecoder::new(&include_bytes!("../../../assets/market-stalls-v2.bin.gz")[..])
        .take((MARKET_SIZE+1) as u64).read_to_end(&mut b)?;
    ensure!(b.len()==MARKET_SIZE && crate::asset_hash::sha256(&b)==[0xa0,0xe9,0xbf,0xcb,0x47,0xc3,0x30,0xcc,0x38,0xef,0x92,0xd4,0x8c,0x65,0xfd,0x81,0x34,0xfc,0x6e,0x4c,0xe1,0x58,0x70,0x7f,0xfc,0xb6,0x41,0x0f,0xb9,0xc6,0x16,0x1c],
        "Source market cards and geometry");
    ensure!(STALL_VERTICES.iter().enumerate().all(|(i,n)|b[4*i..4*i+4]==n.to_le_bytes())
        && 48+512*1024*4+44*STALL_VERTICES.iter().sum::<u32>() as usize==MARKET_SIZE,"market mesh ranges");
    Ok(b)
}
