//! Whole shopfronts: one shop to a unit of one or two bays, each with its own door,
//! windows, fascia and paper. The art is rust/assets/shop-art-v1 (assets/facades/shop-art.mjs).
//! Everything is in wall metres: x along the wall (right to left as seen from the street),
//! y up from the pavement, z out.
use super::{
    kit::{self, Face},
    *,
};
use std::sync::LazyLock;

#[derive(serde::Deserialize)]
struct Art {
    set: String,
    #[serde(default)]
    name: String,
    rect: [f64; 4],
    #[serde(default = "none")]
    word: i32,
    #[serde(default)]
    words: Vec<i32>,
    #[serde(default)]
    make: String,
    #[serde(default)]
    colour: String,
    #[serde(default = "none")]
    stock: i32,
    #[serde(default)]
    frost: bool,
}
fn none() -> i32 {
    -1
}
static ART: LazyLock<Vec<Art>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../../assets/shop-art-v1.json")).expect("shop art list")
});
const SHEET: V = [2048., 4608.];
/// Closing hour for lights that stay on until morning.
const ALWAYS: u32 = 31;

#[derive(Clone, Copy)]
struct Mat {
    kind: i32,
    layer: i32,
    paint: Option<[f64; 3]>,
    tile: Option<u32>,
}
const fn plain(kind: i32) -> Mat {
    Mat { kind, layer: 0, paint: None, tile: None }
}
const PLASTER: Mat = Mat { kind: 0, layer: -1, paint: None, tile: None };
const STONE: Mat = plain(3);
const ZINC: Mat = plain(15);
const IRON: Mat = plain(8);
const BRASS: Mat = plain(6);
fn paint(hex: u32) -> Mat {
    Mat { kind: 11, layer: 0, paint: Some(color(hex)), tile: None }
}
/// Repeating 0.9 m squares at the foot of the sheet.
#[derive(Clone, Copy)]
enum Tile {
    Cream,
    Green,
    Mosaic,
    Oxblood,
    Terrazzo,
    Granite,
    Wood,
    Ribbed,
}
fn tiled(t: Tile) -> Mat {
    Mat { kind: 13, layer: 0, paint: None, tile: Some(t as u32 + 1) }
}

#[derive(Default)]
struct Build {
    faces: Vec<Face>,
}
type R = [f64; 4];
impl Build {
    /// Corners anticlockwise as seen from outside with x drawn to the right.
    fn quad(&mut self, p: [[f64; 3]; 4], m: Mat, ao: f64) {
        let mut points = p.map(|p| P::new(p[0], p[1], p[2]));
        let mut finish = None;
        if let Some(tile) = m.tile {
            let across = (0..3).find(|&k| p.iter().all(|q| (q[k] - p[0][k]).abs() < 1e-6)).unwrap_or(2);
            let (a, b) = [(2, 1), (0, 2), (0, 1)][across];
            for (q, p) in points.iter_mut().zip(p) {
                q.uv = Some([p[a] / 0.9 + 4., 40. - p[b] / 0.9]);
            }
            finish = Some(-f64::from(1 + 32 * tile));
        }
        self.faces.push(Face {
            points: points.to_vec(),
            layer: m.layer,
            kind: m.kind,
            ao,
            paint: m.paint,
            finish,
        });
    }
    fn front(&mut self, [l, b, r, t]: R, z: f64, m: Mat, ao: f64) {
        if r > l + 1e-4 && t > b + 1e-4 {
            self.quad([[l, b, z], [r, b, z], [r, t, z], [l, t, z]], m, ao);
        }
    }
    fn above(&mut self, [l, r]: [f64; 2], y: f64, [z0, z1]: [f64; 2], m: Mat, ao: f64) {
        self.quad([[l, y, z1], [r, y, z1], [r, y, z0], [l, y, z0]], m, ao);
    }
    fn below(&mut self, [l, r]: [f64; 2], y: f64, [z0, z1]: [f64; 2], m: Mat, ao: f64) {
        self.quad([[l, y, z0], [r, y, z0], [r, y, z1], [l, y, z1]], m, ao);
    }
    /// The cheek facing towards greater x.
    fn plus(&mut self, x: f64, [b, t]: [f64; 2], [z0, z1]: [f64; 2], m: Mat, ao: f64) {
        self.quad([[x, b, z1], [x, b, z0], [x, t, z0], [x, t, z1]], m, ao);
    }
    fn minus(&mut self, x: f64, [b, t]: [f64; 2], [z0, z1]: [f64; 2], m: Mat, ao: f64) {
        self.quad([[x, b, z0], [x, b, z1], [x, t, z1], [x, t, z0]], m, ao);
    }
    fn block(&mut self, [l, b, r, t]: R, z: [f64; 2], m: Mat) {
        self.front([l, b, r, t], z[1], m, 1.);
        self.above([l, r], t, z, m, 0.97);
        self.below([l, r], b, z, m, 0.68);
        self.plus(r, [b, t], z, m, 0.86);
        self.minus(l, [b, t], z, m, 0.86);
    }
    fn post(&mut self, [l, b, r, t]: R, z: [f64; 2], m: Mat) {
        self.front([l, b, r, t], z[1], m, 1.);
        self.plus(r, [b, t], z, m, 0.8);
        self.minus(l, [b, t], z, m, 0.8);
    }
    fn rail(&mut self, [l, b, r, t]: R, z: [f64; 2], m: Mat) {
        self.front([l, b, r, t], z[1], m, 1.);
        self.above([l, r], t, z, m, 0.95);
        self.below([l, r], b, z, m, 0.65);
    }
    /// The four faces lining a hole, looking inwards.
    fn reveal(&mut self, [l, b, r, t]: R, z: [f64; 2], m: Mat) {
        self.plus(l, [b, t], z, m, 0.78);
        self.minus(r, [b, t], z, m, 0.78);
        self.below([l, r], t, z, m, 0.6);
    }
    fn art(&mut self, [l, b, r, t]: R, z: f64, a: &Art, until: u32) {
        let [u, v, w, h] = a.rect;
        // Half a texel in, so neighbours on the sheet stay out of the filter.
        let (u0, u1) = ((u + w - 0.6) / SHEET[0], (u + 0.6) / SHEET[0]);
        let (v0, v1) = ((v + h - 0.6) / SHEET[1], (v + 0.6) / SHEET[1]);
        let at = |x, y, u, v| {
            let mut p = P::new(x, y, z);
            p.uv = Some([u, v]);
            p
        };
        self.sign(vec![at(l, b, u0, v0), at(r, b, u1, v0), at(r, t, u1, v1), at(l, t, u0, v1)], until);
    }
    fn sign(&mut self, points: Vec<P>, until: u32) {
        self.faces.push(Face {
            points,
            layer: 0,
            kind: 13,
            ao: 1.,
            paint: None,
            finish: Some(-f64::from(1 + until)),
        });
    }
    fn glass(&mut self, r: R, z: f64, value: f64) {
        self.front(r, z, plain(9), 0.94);
        if let Some(f) = self.faces.last_mut() {
            f.finish = Some(value);
        }
    }
    fn course(&mut self, [l, r]: [f64; 2], profile: &[V], kind: i32, light: Option<&[f64]>) {
        if r <= l + 0.02 {
            return;
        }
        for i in 1..profile.len() {
            let ([y, z], [h, d]) = (profile[i - 1], profile[i]);
            let mut p = [P::new(l, y, z), P::new(r, y, z), P::new(r, h, d), P::new(l, h, d)];
            if let Some(light) = light {
                for (p, i) in p.iter_mut().zip([i - 1, i - 1, i, i]) {
                    p.light = light[i];
                }
            }
            self.faces.push(Face {
                points: p.to_vec(),
                layer: if kind == 0 { -1 } else { 0 },
                kind,
                ao: 1.,
                paint: None,
                finish: None,
            });
        }
    }
}

pub(super) struct BoardAt {
    pub bay: usize,
    pub x: f64,
    pub word: i32,
    pub paint: [f64; 3],
}
#[derive(Default)]
pub(super) struct Fronts {
    pub faces: Vec<Face>,
    pub covered: Vec<bool>,
    /// Stretches of pavement edge that must stay clear for customers.
    pub doors: Vec<[f64; 2]>,
    pub boards: Vec<BoardAt>,
    /// Lit windows and how late: 0 until ten or so, 1 past midnight, 2 till morning.
    pub lights: Vec<([f64; 2], u8)>,
}
impl Fronts {
    pub fn covers(&self, bay: usize) -> bool {
        self.covered.get(bay).copied().unwrap_or_default()
    }
    pub fn bytes(&self) -> usize {
        self.faces.capacity() * size_of::<Face>()
            + self.faces.iter().map(|f| f.points.capacity() * size_of::<P>()).sum::<usize>()
    }
}

pub(super) struct Row<'a> {
    pub wall: &'a Wall,
    pub width: f64,
    pub bay: f64,
    pub bays: usize,
    pub ground: f64,
    pub style: usize,
    pub interwar: bool,
    pub seed: f64,
    /// Pipes, meter doors and number plates already on this wall.
    pub busy: &'a [[f64; 2]],
}
/// shops.json codes a trade with the shop's own number above it, 63 for no trade word.
pub(super) fn identity(code: i32) -> (i32, u32) {
    if code < 64 { (code, 0) } else { (if code % 64 == 63 { -1 } else { code % 64 }, code as u32 / 64) }
}
/// A steady number in 0..1 for one choice about one shop.
fn chance(key: u32, salt: u32) -> f64 {
    let mut h = key.wrapping_mul(0x9e37_79b1) ^ salt.wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    f64::from(h ^ (h >> 15)) / 4_294_967_296.
}
fn choose<T: Copy>(from: &[T], key: u32, salt: u32) -> T {
    from[(chance(key, salt) * from.len() as f64) as usize]
}
fn word_is(word: i32, list: &[&str]) -> bool {
    tables().words.get(word.max(0) as usize).is_some_and(|w| word >= 0 && list.contains(&w.as_str()))
}
fn word(name: &str) -> i32 {
    tables().words.iter().position(|w| w == name).map_or(-1, |i| i as i32)
}
/// How often a shop the map leaves unnamed trades in what.
const COMMON: [(&str, u32); 24] = [
    ("POTRAVINY", 10), ("RESTAURACE", 9), ("KAVÁRNA", 8), ("KADEŘNICTVÍ", 9), ("KOSMETIKA", 6), ("MÓDA", 8),
    ("PIVNICE", 5), ("BISTRO", 6), ("TRAFIKA", 5), ("PEKAŘSTVÍ", 4), ("KVĚTINY", 4), ("LÉKÁRNA", 2),
    ("OPTIKA", 3), ("MOBILY", 4), ("REALITY", 4), ("ŠPERKY", 3), ("VINOTÉKA", 3), ("KNIHKUPECTVÍ", 2),
    ("ELEKTRO", 2), ("BAR", 3), ("OBUV", 2), ("GALERIE", 2), ("PAPÍRNICTVÍ", 2), ("ŘEZNICTVÍ", 2),
];
/// The drawn window interior nearest to each trade.
fn stock_of(word: i32) -> i32 {
    if let Some(i) = tables().stock_signs.iter().position(|w| *w == word)
        && i != 14
    {
        return i as i32;
    }
    match tables().words.get(word.max(0) as usize).map(String::as_str) {
        _ if word < 0 => 3,
        Some("PIVNICE" | "BAR") => 20,
        Some("RESTAURACE") => 21,
        Some("TRAFIKA") => 22,
        Some("BISTRO") => 24,
        Some("ZMRZLINA" | "CUKRÁRNA") => 4,
        Some("OVOCE A ZELENINA") => 11,
        Some("DROGERIE") => 7,
        Some("SMĚNÁRNA" | "BANKA") => 9,
        Some("PAPÍRNICTVÍ") => 27,
        Some("ZAHRADNICTVÍ") => 2,
        Some("MASÁŽE") => 12,
        _ => 3,
    }
}
/// The hour each trade puts its lights out; past midnight counts on from 24.
fn closing(word: i32, key: u32) -> u32 {
    let r = chance(key, 40);
    if word_is(word, &["PIVNICE", "BAR"]) {
        if r < 0.2 { ALWAYS } else { 26 }
    } else if word_is(word, &["RESTAURACE", "BISTRO"]) {
        22 + (r * 3.) as u32
    } else if word_is(word, &["POTRAVINY"]) {
        [21, 22, 23, 24, ALWAYS][(r * 5.) as usize]
    } else if word_is(word, &["KAVÁRNA", "TRAFIKA", "VINOTÉKA", "KOSMETIKA", "SMĚNÁRNA", "ZMRZLINA"]) {
        19 + (r * 4.) as u32
    } else if r < 0.28 {
        // Many shops leave the window lit for passers-by.
        ALWAYS
    } else {
        18 + (r * 3.) as u32
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Painted timber standing proud of the wall, with pilasters and a cornice.
    Timber,
    /// Aluminium frames and a tiled or ribbed base from the 1960s to the 1980s.
    Aluminium,
    /// A flat dark or white panel with almost frameless glass.
    Modern,
    /// Plastic frames set in the plaster, often under a lightbox.
    Plaster,
    /// Timber deep in a stone surround.
    Stone,
}
struct Unit {
    from: usize,
    count: usize,
    key: u32,
    word: i32,
    /// An unnamed place on the map keeps a trade without a word of its own.
    open: bool,
}

/// `displays` are mapped shops: bay to (window interior, trade, identity).
pub(super) fn plan(
    row: &Row,
    displays: &BTreeMap<usize, (i32, i32, u32)>,
    module_at: &impl Fn(usize, usize) -> usize,
    meter: &mut Meter,
) -> Result<Fronts> {
    let mut out = Fronts { covered: vec![false; row.bays], ..Default::default() };
    let shop = |j: usize| {
        let layer = module_at(j, 0);
        tables().shopfronts.contains(&layer) && fits(row.wall, layer, j, 0., row.ground, row.bay)
    };
    let mut j = 0;
    let mut last = -1;
    while j < row.bays {
        if !shop(j) {
            j += 1;
            continue;
        }
        let pair = j + 1 < row.bays
            && shop(j + 1)
            && j.is_multiple_of(2)
            && !(displays.contains_key(&j) && displays.contains_key(&(j + 1)));
        let count = 1 + usize::from(pair);
        let mapped = displays.get(&j).or_else(|| displays.get(&(j + 1)).filter(|_| pair));
        let own = (row.seed as u32) * 64 + j as u32 / 2 + (row.width * 8.) as u32 * 65536;
        let unit = match mapped {
            Some(&(_, word, key)) => Unit { from: j, count, key: if key == 0 { own } else { key }, word, open: true },
            None => {
                let mut n = (chance(own, 1) * f64::from(COMMON.iter().map(|c| c.1).sum::<u32>())) as u32;
                let name = COMMON
                    .iter()
                    .find(|c| {
                        let hit = n < c.1;
                        n = n.wrapping_sub(c.1);
                        hit
                    })
                    .map_or("MÓDA", |c| c.0);
                Unit { from: j, count, key: own, word: word(name), open: chance(own, 2) > 0.11 }
            }
        };
        meter.tick(64 + row.wall.input.len() * 24)?;
        if let Some(sign) = build(row, &unit, last, &mut out) {
            last = sign;
            out.covered[j] = true;
            if pair {
                out.covered[j + 1] = true;
            }
        }
        j += count;
    }
    meter.tick(out.faces.len() * 4)?;
    meter.scratch += out.bytes();
    ensure!(meter.scratch + meter.output_bytes * 2 <= meter.limit, "shopfront faces phase");
    Ok(out)
}

/// Old Town, New Town by the river and Malá Strana, in map metres.
fn historic(w: &Wall) -> bool {
    let x = f64::from(w.bounds[0][0] + w.bounds[1][0]) * 0.5;
    let y = -f64::from(w.bounds[0][2] + w.bounds[1][2]) * 0.5;
    (x + 3170.).hypot(y - 3099.) < 620. || (x + 4400.).hypot(y - 3080.) < 520.
}
const TIMBER: [u32; 9] = [
    0x2c3f33, 0x5a2420, 0x24344a, 0x4a2f1d, 0x23211f, 0xcfc4a6, 0x5c6348, 0x74482a, 0x30484c,
];

#[allow(clippy::too_many_lines, reason = "one front from pavement to cornice, in building order")]
fn build(row: &Row, unit: &Unit, last: i32, out: &mut Fronts) -> Option<i32> {
    let key = unit.key;
    let old = historic(row.wall);
    let panel = row.style == 3;
    let is = |list: &[&str]| word_is(unit.word, list);
    // The sign comes first: how it is made decides what front goes with it.
    let candidates = ART
        .iter()
        .enumerate()
        .filter(|(i, a)| a.set == "fascia" && a.word == unit.word && *i as i32 != last)
        .collect::<Vec<_>>();
    let weight = |a: &Art| match a.make.as_str() {
        "L" => if old { 0.12 } else if panel { 2.4 } else { 1. },
        "B" => if old { 0.06 } else { 1. },
        "P" => if panel { 0.15 } else if old { 2.2 } else { 1. },
        "C" => if old { 1.6 } else { 0.9 },
        _ => 0.8,
    };
    let total = candidates.iter().map(|(_, a)| weight(a)).sum::<f64>();
    let mut at = chance(key, 3) * total;
    let (index, name) = candidates
        .iter()
        .find(|(_, a)| {
            at -= weight(a);
            at <= 0.
        })
        .or(candidates.last())
        .copied()?;
    let mix = chance(key, 4);
    let kind = match name.make.as_str() {
        "P" => if old && mix < 0.3 { Kind::Stone } else { Kind::Timber },
        "N" => if mix < 0.5 { Kind::Modern } else { Kind::Timber },
        "C" if panel => if mix < 0.6 { Kind::Modern } else { Kind::Aluminium },
        "C" if old => if mix < 0.6 { Kind::Stone } else if mix < 0.8 { Kind::Timber } else { Kind::Modern },
        "C" => if mix < 0.45 { Kind::Modern } else if mix < 0.8 { Kind::Plaster } else { Kind::Stone },
        _ if panel || row.interwar => if mix < 0.8 { Kind::Aluminium } else { Kind::Plaster },
        "B" => if mix < 0.7 { Kind::Plaster } else { Kind::Aluminium },
        _ => if mix < 0.62 { Kind::Plaster } else if mix < 0.85 { Kind::Aluminium } else { Kind::Modern },
    };
    let (x0, x1) = (unit.from as f64 * row.bay, (unit.from + unit.count) as f64 * row.bay);
    // Stand clear of whatever else hangs on this wall.
    let margin = match kind {
        Kind::Timber => 0.17,
        Kind::Aluminium | Kind::Modern => 0.12,
        Kind::Plaster => 0.30,
        Kind::Stone => 0.42,
    };
    let (mut l, mut r) = (x0 + margin, x1 - margin);
    for &[a, b] in row.busy {
        if b + 0.05 < l || a - 0.05 > r {
            continue;
        }
        if (a + b) * 0.5 < (l + r) * 0.5 { l = l.max(b + 0.12) } else { r = r.min(a - 0.12) }
    }
    if r - l < 2. {
        return None;
    }
    let cornice = if row.style < 2 { 0.275 } else { 0.13 };
    let ceiling = row.ground - cornice - 0.03;
    let sign_h = ((r - l) / 8.4).clamp(0.30, if row.style < 2 { 0.56 } else { 0.42 });
    let top = (ceiling - sign_h - 0.1).min(match kind {
        Kind::Timber => 3.05,
        Kind::Stone => 2.95,
        _ => 2.85,
    });
    if top < 2.15 {
        return None;
    }
    let wide = r - l;
    if ![l - 0.05, l + wide * 0.25, (l + r) * 0.5, l + wide * 0.75, r + 0.05]
        .iter()
        .all(|&x| [0.06, 1.2, top, ceiling].iter().all(|&y| on_wall(row.wall, x, y)))
    {
        return None;
    }
    let until = if unit.open { closing(unit.word, key) } else { 0 };
    let stock = if !unit.open { 14 } else if name.stock >= 0 { name.stock } else { stock_of(unit.word) };
    let blind = !old && unit.open && until != ALWAYS && kind != Kind::Stone && chance(key, 5) < 0.4;
    let frost = if name.frost || is(&["KOSMETIKA", "MASÁŽE", "BANKA"]) && chance(key, 6) < 0.6 {
        1 + u32::from(chance(key, 7) < 0.4)
    } else {
        0
    };
    // Down after closing: 1 a steel shutter, 2 a see-through roller grille.
    let guard = if blind {
        1
    } else if unit.open && kind != Kind::Timber && chance(key, 19) < if is(&["ŠPERKY", "TRAFIKA", "ELEKTRO", "MOBILY"]) { 0.8 } else { 0.16 } {
        2
    } else {
        0
    };
    let sill = match kind {
        Kind::Timber => 0.62,
        Kind::Aluminium => 0.36,
        Kind::Modern => 0.12,
        Kind::Plaster => 0.70,
        Kind::Stone => 0.66,
    } + 0.16 * chance(key, 14) * f64::from(u8::from(kind != Kind::Modern));
    // Goods on a podium just inside the glass, in tenths of a metre, for the trades that have
    // a row of them on the sheet (native_display.wgsl picks the row).
    let podium = if frost < 2 && matches!(stock, 0..=6 | 8..=13 | 16 | 18 | 20 | 21 | 24..=27) && chance(key, 43) < 0.8 {
        ((sill + 0.06) * 10.).ceil() as u32
    } else {
        0
    };
    let pane_value = f64::from(stock + 1) + 64. * f64::from(1 + until + 32 * frost + 128 * guard + 512 * podium);
    let hex = u32::from_str_radix(name.colour.trim_start_matches('#'), 16).unwrap_or(0x333333);
    let tone = color(hex).iter().sum::<f64>() / 3.;

    let mut b = Build::default();
    let (frame, foot, plank) = match kind {
        Kind::Timber => {
            let c = if name.make == "P" && chance(key, 8) < 0.75 { hex } else { choose(&TIMBER, key, 9) };
            (paint(c), paint(c), 0.055)
        }
        Kind::Aluminium => {
            let c = [ZINC, paint(0x8d9294), paint(0x4b3a2b), paint(0xd8d8d2)][(chance(key, 9) * 4.) as usize];
            (c, tiled(choose(&[Tile::Mosaic, Tile::Ribbed, Tile::Terrazzo, Tile::Green, Tile::Granite], key, 10)), 0.045)
        }
        Kind::Modern => {
            // Dark letters want a pale panel and the other way round.
            let c = if name.make == "C" && tone < 0.12 {
                choose(&[0xe9e7e1, 0xd8d2c4, 0xbfc3c1], key, 9)
            } else {
                choose(&[0x292b2d, 0x161616, 0x3b3f41, 0x33291f], key, 9)
            };
            (paint(c), paint(c), 0.035)
        }
        Kind::Plaster => (
            paint(choose(&[0xe4e4df, 0xe4e4df, 0x5b3a22, 0x3c4043, 0xe4e4df, 0x274a35], key, 9)),
            PLASTER,
            0.065,
        ),
        Kind::Stone => (paint(choose(&[0x3a2718, 0x23211f, 0x2b3b32, 0x4d3019], key, 9)), STONE, 0.06),
    };
    // Glass plane, and how far the frame stands in front of it.
    let g = match kind {
        Kind::Timber => 0.0,
        Kind::Aluminium => -0.09,
        Kind::Modern => -0.05,
        Kind::Plaster => -0.17,
        Kind::Stone => -0.27,
    };
    let fz = [g - 0.01, g + 0.045];

    // The wall that is left around the opening.
    let hole = [l, 0., r, top];
    b.front([x0, 0., l, row.ground], 0., PLASTER, 1.);
    b.front([r, 0., x1, row.ground], 0., PLASTER, 1.);
    b.front([l, top, r, row.ground], 0., PLASTER, 1.);
    let plinth: &[V] = if panel {
        &[[0.01, 0.002], [0.025, 0.035], [0.33, 0.035], [0.35, 0.002]]
    } else {
        &[[0.01, 0.002], [0.04, 0.057], [0.47, 0.057], [0.50, 0.071], [0.54, 0.071], [0.57, 0.003]]
    };
    let band = if matches!(kind, Kind::Stone) { 0.2 } else { 0.0 };
    for side in [[x0, l - band], [r + band, x1]] {
        b.course(side, plinth, 4, None);
    }
    let e = row.ground - 0.025;
    if !panel {
        let heavy: &[V] = &[
            [e - 0.25, 0.003], [e - 0.23, 0.045], [e - 0.15, 0.050], [e - 0.12, 0.10],
            [e - 0.074, 0.12], [e - 0.052, 0.16], [e - 0.019, 0.16], [e, 0.003],
        ];
        let light: &[V] = &[[e - 0.105, 0.003], [e - 0.096, 0.054], [e - 0.018, 0.054], [e, 0.003]];
        b.course([x0, x1], if row.style < 2 { heavy } else { light }, 3, None);
    }
    b.reveal(hole, [g, 0.], match kind {
        Kind::Timber | Kind::Modern => frame,
        Kind::Stone => STONE,
        Kind::Aluminium => foot,
        Kind::Plaster => PLASTER,
    });

    // ---- Openings: a door and one to four windows ----
    let double = wide > 4.6 && chance(key, 11) < 0.35;
    let dw = if double { 1.5 } else { 0.98 };
    let place = if wide > 4. { (chance(key, 12) * 3.) as usize } else { usize::from(chance(key, 12) < 0.5) * 2 };
    let dl = match place {
        0 => l + 0.04,
        1 => (l + r - dw) * 0.5,
        _ => r - dw - 0.04,
    };
    let dr = dl + dw;
    let lobby = match kind {
        Kind::Timber | Kind::Aluminium if wide > 3.2 && chance(key, 13) < 0.6 => 0.62,
        Kind::Timber => 0.2,
        _ => 0.04,
    };
    let head = match kind {
        Kind::Timber | Kind::Stone => Some((top - 0.55).max(2.12)),
        Kind::Aluminium if chance(key, 15) < 0.6 => Some((top - 0.45).max(2.1)),
        _ => None,
    }
    .filter(|h| top - h > 0.3);
    let step = match kind {
        Kind::Timber => 1.25,
        Kind::Aluminium => 1.7,
        Kind::Modern => 2.4,
        Kind::Plaster => 1.5,
        Kind::Stone => 1.6,
    };
    let cash = is(&["BANKA"]);
    let mut windows = Vec::<R>::new();
    for [a, c] in [[l, dl], [dr, r]] {
        if c - a < 0.35 {
            // A sliver beside the door is closed with the frame's own material.
            b.front([a, 0., c, top], g + 0.03, if kind == Kind::Plaster { PLASTER } else { frame }, 0.95);
            continue;
        }
        let n = ((c - a) / step).ceil().max(1.);
        let w = (c - a) / n;
        // Base below the glass, with raised panels on timber.
        b.front([a, 0., c, sill], g + 0.05, foot, 0.96);
        b.above([a, c], sill, [g, g + 0.05], if kind == Kind::Plaster { ZINC } else { frame }, 1.);
        b.rail([a, sill, c, sill + plank], fz, frame);
        b.rail([a, top - plank, c, top], fz, frame);
        if let Some(h) = head {
            b.rail([a, h - plank * 0.5, c, h + plank * 0.5], fz, frame);
        }
        for i in 0..=n as usize {
            let x = a + i as f64 * w;
            let (p, q) = ((x - plank * 0.5).max(a), (x + plank * 0.5).min(c));
            b.post([p, sill, q, top], fz, frame);
        }
        for i in 0..n as usize {
            let (p, q) = (a + i as f64 * w, a + (i + 1) as f64 * w);
            let pane = [p + plank * 0.5, sill + plank, q - plank * 0.5, head.unwrap_or(top) - plank * 0.5];
            b.glass([pane[0], pane[1], pane[2], top - plank], g, pane_value);
            if kind == Kind::Timber {
                b.block([p + 0.13, 0.17, q - 0.13, sill - 0.11], [g + 0.05, g + 0.072], frame);
            }
            windows.push(pane);
        }
        if kind == Kind::Timber {
            b.rail([a, 0., c, 0.09], [g + 0.05, g + 0.075], frame);
        }
    }
    // The door, set back in its lobby where there is one.
    let dz = g - lobby;
    let step_y = 0.10;
    let floor = tiled(if old { Tile::Granite } else { choose(&[Tile::Terrazzo, Tile::Mosaic, Tile::Granite], key, 16) });
    b.rail([dl, 0., dr, step_y], [dz, g + 0.05], STONE);
    if lobby > 0.1 {
        b.above([dl, dr], step_y + 0.002, [dz, g + 0.02], floor, 0.85);
        b.below([dl, dr], top, [dz, g + 0.02], frame, 0.6);
        for low in [true, false] {
            let x = if low { dl } else { dr };
            let mut cheek = |y: [f64; 2], m: Mat, ao: f64, value: Option<f64>| {
                if low { b.plus(x, y, [dz, g], m, ao) } else { b.minus(x, y, [dz, g], m, ao) }
                if let (Some(v), Some(f)) = (value, b.faces.last_mut()) {
                    f.finish = Some(v);
                }
            };
            if (if low { dl - l } else { r - dr }) > 0.35 {
                cheek([step_y, sill], foot, 0.72, None);
                cheek([sill, top], plain(9), 0.8, Some(pane_value));
            } else {
                cheek([step_y, top], frame, 0.7, None);
            }
        }
    } else {
        b.plus(dl, [step_y, top], [dz, g + 0.04], frame, 0.8);
        b.minus(dr, [step_y, top], [dz, g + 0.04], frame, 0.8);
    }
    let leaf_top = 2.12f64.min(top - 0.06);
    b.post([dl, step_y, dl + 0.05, top], [dz, dz + 0.05], frame);
    b.post([dr - 0.05, step_y, dr, top], [dz, dz + 0.05], frame);
    b.rail([dl, leaf_top, dr, leaf_top + 0.055], [dz, dz + 0.05], frame);
    if top - leaf_top > 0.2 {
        b.glass([dl + 0.05, leaf_top + 0.055, dr - 0.05, top], dz, pane_value);
    }
    let leaves = if double { vec![[dl + 0.05, (dl + dr) * 0.5], [(dl + dr) * 0.5, dr - 0.05]] } else { vec![[dl + 0.05, dr - 0.05]] };
    let kick = match kind {
        Kind::Timber | Kind::Stone => 0.82,
        Kind::Modern => 0.16,
        _ => 0.28,
    };
    let stile = if kind == Kind::Modern { 0.035 } else { 0.085 };
    for (n, &[a, c]) in leaves.iter().enumerate() {
        let z = dz + 0.022;
        b.front([a, step_y, c, step_y + kick], z, frame, 0.95);
        if kick > 0.5 {
            b.block([a + 0.1, step_y + 0.2, c - 0.1, step_y + kick - 0.1], [z, z + 0.018], frame);
            b.front([a + 0.04, step_y + 0.03, c - 0.04, step_y + 0.15], z + 0.004, BRASS, 1.);
        }
        b.front([a, step_y + kick, a + stile, leaf_top], z, frame, 0.95);
        b.front([c - stile, step_y + kick, c, leaf_top], z, frame, 0.95);
        b.front([a + stile, leaf_top - stile, c - stile, leaf_top], z, frame, 0.95);
        let pane = [a + stile, step_y + kick, c - stile, leaf_top - stile];
        b.glass(pane, dz, pane_value);
        let hx = if (n == 0) == double { c - stile * 0.5 } else { a + stile * 0.5 };
        let metal = if matches!(kind, Kind::Timber | Kind::Stone) { BRASS } else { ZINC };
        b.block([hx - 0.014, 1.0, hx + 0.014, if kick > 0.5 { 1.28 } else { 1.55 }], [z + 0.03, z + 0.055], metal);
        // Paper on the door glass: opening hours, then whatever else has collected.
        let paper = |name: &str| ART.iter().find(|a| a.set == "note" && a.name == name);
        let hours = if !unit.open {
            None
        } else if is(&["PIVNICE", "BAR", "RESTAURACE", "BISTRO"]) {
            paper("hours-pub")
        } else if is(&["POTRAVINY"]) {
            paper("hours-late")
        } else if is(&["KAVÁRNA", "CUKRÁRNA", "PEKAŘSTVÍ"]) {
            paper("hours-cafe")
        } else {
            paper("hours-shop")
        };
        let mid = (pane[0] + pane[2]) * 0.5;
        if n == 0 {
            if let Some(a) = hours {
                b.art([mid - 0.12, 1.42, mid + 0.12, 1.78], dz + 0.004, a, 0);
            }
            let spare = ["stickers-cards", "cctv", "no-icecream", "back-soon", "dog", "wifi", "lost-cat", "inventory", "paper", "moved"];
            let skip = if unit.open { 0 } else { 6 };
            for (i, y) in [1.12, 1.80].into_iter().enumerate() {
                let salt = 20 + i as u32;
                if chance(key, salt) < if kind == Kind::Modern { 0.35 } else { 0.7 }
                    && let Some(a) = paper(spare[skip + (chance(key, salt + 4) * (spare.len() - skip) as f64) as usize])
                    && y + 0.25 < pane[3]
                {
                    let x = mid + (chance(key, salt + 8) - 0.5) * 0.28;
                    b.art([x - 0.08, y, x + 0.08, y + 0.24], dz + 0.005, a, 0);
                }
            }
        }
    }

    // ---- On the glass ----
    let find = |set: &str, salt: u32| {
        let fit = ART
            .iter()
            .filter(|a| a.set == set && (a.words.contains(&unit.word) || a.words.contains(&-2) && kind != Kind::Stone))
            .collect::<Vec<_>>();
        (!fit.is_empty()).then(|| choose(&fit, key, salt))
    };
    if !unit.open {
        let paper = ART.iter().find(|a| a.set == "paper");
        let offers = ART.iter().filter(|a| a.set == "let").collect::<Vec<_>>();
        for (i, w) in windows.iter().enumerate() {
            if let Some(a) = paper {
                b.art(*w, g + 0.004, a, 0);
            }
            if i == windows.len() / 2 {
                let half = ((w[2] - w[0]) * 0.45).min(0.75);
                let (x, y) = ((w[0] + w[2]) * 0.5, (w[1] + w[3]) * 0.5 + 0.1);
                b.art([x - half, y - half * 0.375, x + half, y + half * 0.375], g + 0.008, choose(&offers, key, 30), 0);
            }
        }
    } else {
        let cheap = matches!(kind, Kind::Plaster | Kind::Aluminium);
        for (i, w) in windows.iter().enumerate() {
            let salt = 50 + i as u32 * 8;
            let (cw, ch) = (w[2] - w[0], w[3] - w[1]);
            let film = is(&["BAR"]) && cheap
                || cheap && is(&["POTRAVINY", "OVOCE A ZELENINA", "MOBILY", "ŠPERKY", "TRAFIKA", "ELEKTRO", "LÉKÁRNA"])
                    && chance(key, salt) < 0.42;
            if cash && i == 0 {
                if let Some(a) = ART.iter().find(|a| a.set == "atm") {
                    let x = (w[0] + w[2]) * 0.5;
                    b.front(*w, g + 0.012, paint(hex), 1.);
                    b.block([x - 0.44, 0.68, x + 0.44, 1.8], [g, g + 0.07], ZINC);
                    b.art([x - 0.4, 0.73, x + 0.4, 1.73], g + 0.073, a, ALWAYS);
                }
                continue;
            }
            if film && let Some(a) = find("film", salt + 1) {
                let h = ch.min(cw * 0.625).max(ch * 0.5);
                b.art([w[0], w[1], w[2], w[1] + h], g + 0.004, a, until);
                continue;
            }
            if let Some(a) = find("vinyl", salt + 2).filter(|_| chance(key, 31) < 0.45 && cw > 0.8) {
                let h = cw * 0.92 / 16.;
                let y = if chance(key, 32) < 0.5 { w[3] - h * 2.2 } else { w[1] + 0.25 };
                b.art([w[0] + cw * 0.04, y, w[2] - cw * 0.04, y + h], g + 0.004, a, 0);
            }
            let posters = if cheap { 0.62 } else if kind == Kind::Modern { 0.2 } else { 0.3 };
            if chance(key, salt + 3) < posters && cw > 0.6 {
                let two = cheap && cw > 1.25 && chance(key, salt + 4) < 0.4;
                for k in 0..=usize::from(two) {
                    if let Some(a) = find("poster", salt + 5 + k as u32) {
                        let pw = 0.42 + 0.16 * chance(key, salt + 6);
                        let x = w[0] + 0.08 + (cw - pw - 0.16) * if two { k as f64 } else { chance(key, salt + 7) };
                        let y = w[1] + 0.12 + 0.35 * chance(key, salt + 1);
                        b.art([x, y, x + pw, y + pw * 1.5], g + 0.005, a, until);
                    }
                }
            }
        }
    }

    // ---- Around the opening ----
    match kind {
        Kind::Timber => {
            for (a, c) in [(l - 0.15, l + 0.03), (r - 0.03, r + 0.15)] {
                b.post([a, 0., c, top], [0., 0.085], frame);
                b.block([a - 0.02, 0., c + 0.02, 0.32], [0., 0.105], frame);
                b.block([a - 0.02, top - 0.13, c + 0.02, top], [0., 0.11], frame);
                b.block([a + 0.045, 0.45, c - 0.045, top - 0.26], [0.085, 0.097], frame);
            }
        }
        Kind::Aluminium | Kind::Modern => {
            let m = if kind == Kind::Modern { frame } else { foot };
            for (a, c) in [(x0.max(l - 0.12), l), (r, x1.min(r + 0.12))] {
                b.post([a, 0., c, top], [0., 0.03], m);
            }
        }
        Kind::Plaster => {
            let surround = chance(key, 17);
            if surround < 0.5 {
                let m = if surround < 0.3 {
                    tiled(choose(&[Tile::Cream, Tile::Oxblood, Tile::Green, Tile::Granite, Tile::Wood], key, 18))
                } else {
                    paint(choose(&[0xb8a88a, 0x8c3b2c, 0x5f7a6b, 0xd6c08d, 0x6d6f70], key, 18))
                };
                for (a, c) in [(l - 0.24, l), (r, r + 0.24)] {
                    b.post([a.max(x0 + 0.01), 0., c.min(x1 - 0.01), top], [0., 0.02], m);
                }
            }
            if blind {
                b.block([l, top - 0.02, r, top + 0.2], [0., 0.19], ZINC);
            }
        }
        Kind::Stone => {
            for (a, c) in [(l - 0.2, l), (r, r + 0.2)] {
                b.post([a, 0., c, top], [0., 0.06], STONE);
                b.block([a - 0.02, 0., c + 0.02, 0.5], [0., 0.085], STONE);
            }
            b.block([l - 0.22, top, r + 0.22, top + 0.2], [0., 0.075], STONE);
        }
    }

    // ---- The sign ----
    let lift = if kind == Kind::Stone { 0.24 } else if kind == Kind::Plaster && blind { 0.23 } else { 0.03 };
    let low = top + lift;
    let sign_h = sign_h.min(ceiling - low - 0.03);
    let art_w = (sign_h * 8.).min(wide);
    let mid = (l + r) * 0.5;
    let sign_lit = if unit.open { if chance(key, 33) < 0.3 { ALWAYS } else { until } } else { 0 };
    if unit.open && sign_h > 0.2 {
        let band = [l - 0.13, low, r + 0.13, low + sign_h + 0.05];
        let place = [mid - art_w * 0.5, low + 0.025, mid + art_w * 0.5, low + 0.025 + art_w / 8.];
        match (name.make.as_str(), kind) {
            ("L", _) => {
                if matches!(kind, Kind::Aluminium | Kind::Modern) {
                    b.block([band[0].max(x0), band[1], band[2].min(x1), band[3]], [0., 0.06], if kind == Kind::Modern { frame } else { foot });
                }
                b.block(place, [0., 0.17], paint(if tone > 0.35 { 0x9da1a2 } else { 0x2b2d2f }));
                b.art(place, 0.172, name, sign_lit);
            }
            ("B", _) => {
                b.art(place, 0.03, name, 0);
            }
            ("P", _) => {
                b.block(band, [0., 0.1], paint(hex));
                b.block([band[0] - 0.05, band[3], band[2] + 0.05, band[3] + 0.06], [0., 0.2], frame);
                b.art(place, 0.104, name, sign_lit);
            }
            ("N", _) => {
                b.block(band, [0., 0.08], paint(0x17171b));
                b.art(place, 0.11, name, sign_lit);
            }
            (_, Kind::Modern | Kind::Aluminium | Kind::Timber) => {
                let board = if kind == Kind::Modern {
                    frame
                } else if tone < 0.12 {
                    paint(0xdcd6c6)
                } else {
                    paint(0x2a2523)
                };
                b.block([band[0].max(x0), band[1], band[2].min(x1), band[3]], [0., 0.06], board);
                if kind == Kind::Timber {
                    b.block([band[0] - 0.04, band[3], band[2] + 0.04, band[3] + 0.06], [0., 0.17], frame);
                }
                b.art(place, 0.085, name, sign_lit);
            }
            _ => b.art(place, 0.035, name, sign_lit),
        }
    }
    // Gooseneck lamps lean over painted and cut-out names.
    let spare = ceiling - (low + sign_h + 0.12);
    if unit.open && matches!(name.make.as_str(), "P" | "C") && !panel && spare > 0.05 && chance(key, 34) < 0.38 {
        let n = (wide / 1.6).round().max(2.) as usize;
        for i in 0..n {
            let x = l + wide * (i as f64 + 0.5) / n as f64;
            let y = low + sign_h + 0.13;
            b.block([x - 0.012, y, x + 0.012, y + 0.024], [0., 0.42], IRON);
            b.block([x - 0.012, y - 0.07, x + 0.012, y + 0.024], [0.40, 0.424], IRON);
            b.block([x - 0.07, y - 0.13, x + 0.07, y - 0.06], [0.33, 0.47], frame);
        }
    }
    // ---- Awning ----
    let airy = is(&["KAVÁRNA", "CUKRÁRNA", "ŘEZNICTVÍ", "POTRAVINY", "KVĚTINY", "OVOCE A ZELENINA", "RESTAURACE", "PEKAŘSTVÍ", "VINOTÉKA"]);
    if unit.open && top > 2.72 && !blind && chance(key, 35) < if airy { 0.42 } else { 0.14 } {
        let cloth = [
            [0x2f5a3c, 0xe9e2cc], [0x8e2323, 0xe9e2cc], [0x2b456b, 0xe6e6e0], [0xb98a2f, 0xeee5cd],
            [0x5b5148, 0x5b5148], [0x1f3b2c, 0x1f3b2c], [0x7c1f24, 0x7c1f24], [0xc9bfa5, 0xc9bfa5],
        ][(chance(key, 36) * 8.) as usize];
        let (a, c, y, reach) = (l - 0.08, r + 0.08, top - 0.02, 0.95 + 0.35 * chance(key, 37));
        let n = if cloth[0] == cloth[1] { 1 } else { ((c - a) / 0.3).round() as usize };
        let fall = 0.42;
        let edge = (y - fall).max(2.2);
        for i in 0..n {
            let (p, q) = (a + (c - a) * i as f64 / n as f64, a + (c - a) * (i + 1) as f64 / n as f64);
            let m = Mat { kind: 12, layer: 0, paint: Some(color(cloth[i % 2])), tile: None };
            let z = 0.1;
            b.quad([[p, edge, reach], [q, edge, reach], [q, y, z], [p, y, z]], m, 1.);
            b.quad([[p, y, z - 0.004], [q, y, z - 0.004], [q, edge - 0.004, reach], [p, edge - 0.004, reach]], m, 0.62);
            let hang = edge - if n > 1 && i % 2 == 0 { 0.2 } else { 0.17 };
            b.front([p, hang, q, edge], reach, m, 0.95);
            b.quad([[q, hang, reach - 0.004], [p, hang, reach - 0.004], [p, edge, reach - 0.004], [q, edge, reach - 0.004]], m, 0.6);
        }
        b.rail([a, y - 0.03, c, y + 0.07], [0., 0.14], frame);
        for x in [a + 0.06, c - 0.08] {
            b.quad([[x, edge - 0.03, reach - 0.03], [x + 0.02, edge - 0.03, reach - 0.03], [x + 0.02, edge - 0.32, 0.02], [x, edge - 0.32, 0.02]], IRON, 0.8);
            b.quad([[x, edge - 0.3, 0.02], [x + 0.02, edge - 0.3, 0.02], [x + 0.02, edge - 0.01, reach - 0.03], [x, edge - 0.01, reach - 0.03]], IRON, 0.8);
        }
    }
    // ---- Hanging sign ----
    let blades = ART.iter().filter(|a| a.set == "blade" && a.words.contains(&unit.word)).collect::<Vec<_>>();
    let hang = if is(&["LÉKÁRNA"]) { 0.9 } else if is(&["PIVNICE", "TRAFIKA", "BANKA"]) { 0.65 } else { 0.36 };
    if unit.open && !blades.is_empty() && chance(key, 38) < hang {
        let a = choose(&blades, key, 39);
        let size = if row.style == 3 { 0.5 } else { 0.62 };
        let x = if chance(key, 41) < 0.5 { l - 0.02 } else { r + 0.02 };
        let y = (low + sign_h * 0.5 - size * 0.5).clamp(2.35, (ceiling - size).max(2.35));
        let (z0, z1) = (0.24, 0.24 + size);
        let [u, v, w, h] = a.rect;
        let (u0, u1) = ((u + 0.6) / SHEET[0], (u + w - 0.6) / SHEET[0]);
        let (v0, v1) = ((v + h - 0.6) / SHEET[1], (v + 0.6) / SHEET[1]);
        for side in [1., -1.] {
            let at = |y: f64, z: f64, u: f64, v: f64| {
                let mut p = P::new(x + side * 0.05, y, z);
                p.uv = Some([u, v]);
                p
            };
            // As the street sees it x runs leftwards, so the lettering starts at
            // the wall on one face and at the outer edge on the other.
            let points = if side > 0. {
                vec![at(y, z1, u1, v0), at(y, z0, u0, v0), at(y + size, z0, u0, v1), at(y + size, z1, u1, v1)]
            } else {
                vec![at(y, z0, u1, v0), at(y, z1, u0, v0), at(y + size, z1, u0, v1), at(y + size, z0, u1, v1)]
            };
            b.sign(points, sign_lit);
        }
        let rim = paint(0x3a3d3f);
        b.front([x - 0.05, y, x + 0.05, y + size], z1, rim, 1.);
        b.above([x - 0.05, x + 0.05], y + size, [z0, z1], rim, 1.);
        b.below([x - 0.05, x + 0.05], y, [z0, z1], rim, 0.7);
        for y in [y + 0.08, y + size - 0.1] {
            b.block([x - 0.012, y, x + 0.012, y + 0.024], [0., z0 + 0.01], IRON);
        }
    }
    // ---- A chalkboard for food and drink ----
    if unit.open
        && is(&["KAVÁRNA", "PEKAŘSTVÍ", "CUKRÁRNA", "RESTAURACE", "PIVNICE", "BISTRO", "ZMRZLINA"])
        && chance(key, 42) < 0.5
    {
        let x = if (dl + dr) * 0.5 > mid { l + 0.45 } else { r - 0.45 };
        if x + 0.35 < dl || x - 0.35 > dr {
            out.boards.push(BoardAt {
                bay: unit.from.max((x / row.bay) as usize).min(row.bays - 1),
                x,
                word: unit.word,
                paint: color(0x4a2f1d),
            });
        }
    }
    if until > 20 {
        out.lights.push(([l + 0.1, r - 0.1], if until == ALWAYS { 2 } else { u8::from(until > 23) }));
    }
    out.doors.push([dl - 0.12, dr + 0.12]);
    out.faces.append(&mut b.faces);
    Some(index as i32)
}
pub(super) fn chalkboard(b: &BoardAt) -> Vec<Face> {
    kit::chalkboard(b.x, 0.95, b.paint, b.word)
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A plain wall `width` by `height`, facing the street.
    fn wall(width: f32, height: f32) -> Wall {
        let at = |x: f32, y: f32| InputVertex {
            vertex: Vertex { position: [-x, y, 0.], normal: [0., 0., 1.], color: [0.5; 3], uv: [0.; 2] },
            facade: [x, y, width, 0.],
            sky: 1.,
        };
        let (a, b, c, d) = (at(0., -0.5), at(width, -0.5), at(width, height), at(0., height));
        Wall {
            id: 1,
            parents: Vec::new(),
            input: vec![a, c, b, a, d, c],
            links: Vec::new(),
            bounds: [[-width, 0., 0.], [0., height, 0.]],
            normal: [0., 0., 1.],
            shops: Vec::new(),
            plaques: Vec::new(),
        }
    }
    #[test]
    fn every_trade_and_style_makes_a_sound_front() {
        let mut most = 0;
        let mut built = 0;
        for style in 0..5 {
            let ground = tables().f_ground[style];
            let bay = tables().f_bay[style];
            for bays in 1..=2 {
                let width = bay * bays as f64;
                let wall = wall(width as f32, 12.);
                for word in -1..38 {
                    for n in 0..12u32 {
                        let row = Row { wall: &wall, width, bay, bays, ground, style, interwar: false, seed: 5., busy: &[] };
                        let unit = Unit { from: 0, count: bays, key: n * 7919 + 3, word, open: n != 5 };
                        let mut out = Fronts::default();
                        if build(&row, &unit, -1, &mut out).is_none() {
                            continue;
                        }
                        built += 1;
                        for f in &out.faces {
                            for p in &f.points {
                                assert!([p.x, p.y, p.z].iter().all(|v| v.is_finite()), "{word} {n}");
                                assert!(p.y >= 0. && p.y <= ground + 1e-9 && p.z > -1.2 && p.z < 1.6, "{word} {n} {p:?}");
                                assert!(p.uv.is_none() == (f.kind != 13 || f.finish.is_none()));
                            }
                        }
                        most = most.max(out.faces.len());
                    }
                }
            }
        }
        println!("{built} fronts, at most {most} faces");
        assert!(built > 3000 && most < 520, "{built} {most}");
    }
    /// Writes a street of fronts for assets/facades/shop-fronts-preview.py to render, so that
    /// they can be judged without the game: SHOP_FRONTS=out.json cargo test … -- --ignored
    #[test]
    #[ignore = "writes a file for the preview"]
    fn write_preview() {
        let Ok(path) = std::env::var("SHOP_FRONTS") else { return };
        let mut streets = Vec::new();
        // Style, houses of two or four bays, trades.
        for (street, style, words) in [
            ("vinohrady", 1, [16, 4, 19, 10, 7, 14, 21, -1]),
            ("zizkov", 2, [8, 26, 20, 5, 34, 17, 6, 2]),
            ("estate", 3, [16, 26, 10, 8, 19, 30, 7, 11]),
            ("old town", 0, [18, 4, 0, 21, 5, 24, 3, 13]),
        ] {
            let (ground, bay) = (tables().f_ground[style], tables().f_bay[style]);
            let width = bay * 2.;
            let mut last = -1;
            let mut fronts = Vec::new();
            for (n, word) in words.into_iter().enumerate() {
                let mut wall = wall(width as f32, 12.);
                if street == "old town" {
                    wall.bounds = [[-3170., 0., -3099.], [-3170., 12., -3099.]];
                }
                let row = Row { wall: &wall, width, bay, bays: 2, ground, style, interwar: false, seed: 5., busy: &[] };
                let unit = Unit { from: 0, count: 2, key: n as u32 * 7919 + 11, word, open: n != 6 || style != 2 };
                let mut out = Fronts::default();
                last = build(&row, &unit, last, &mut out).unwrap_or(-1);
                let faces = out
                    .faces
                    .iter()
                    .map(|f| {
                        serde_json::json!({
                            "kind": f.kind, "layer": f.layer, "ao": f.ao, "paint": f.paint, "finish": f.finish,
                            "points": f.points.iter().map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>(),
                            "uv": f.points.iter().filter_map(|p| p.uv).collect::<Vec<_>>(),
                        })
                    })
                    .collect::<Vec<_>>();
                fronts.push(faces);
            }
            streets.push(serde_json::json!({ "name": street, "width": width, "ground": ground, "fronts": fronts }));
        }
        std::fs::write(path, serde_json::to_vec(&streets).unwrap()).unwrap();
    }
}
