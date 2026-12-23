//! Whole shopfronts: one shop to a unit of one to five bays, each with its own floor, door,
//! windows, fascia and paper. The art is rust/assets/shop-art-v1 (assets/facades/shop-art.mjs).
//! Everything is in wall metres: x along the wall (right to left as seen from the street),
//! y up from the shop's floor, which lies at the pavement by its door, z out.
use super::{
    kit::{self, Face},
    *,
};
use signs::{Make, Name};
use std::sync::LazyLock;

#[derive(serde::Deserialize, Clone)]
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
/// The drawn sheet, and the slots for names from the map below it.
const DRAWN: f64 = 4608.;
pub(super) const SHEET: V = [2048., DRAWN + 960.];
/// Closing hour for lights that stay on until morning.
const ALWAYS: u32 = 31;

#[derive(Clone, Copy)]
struct Mat {
    kind: i32,
    layer: i32,
    paint: Option<[f64; 3]>,
    tile: Option<u32>,
    /// What lies under the paint, for native_paint.wgsl and native_metals.wgsl.
    under: f64,
}
/// Painted wood, factory-coated metal, plastic, and polished brass among the metals.
const WOOD: f64 = -11.;
const COATED: f64 = -12.;
const PLASTIC: f64 = -13.;
const fn plain(kind: i32) -> Mat {
    Mat { kind, layer: 0, paint: None, tile: None, under: 0. }
}
/// Plain render, and render ruled into courses: 200 + twice the finish in native_masonry.wgsl.
const PLASTER: Mat = Mat { kind: 0, layer: -1, paint: None, tile: None, under: 0. };
const RULED: Mat = Mat { layer: -1, ..PLASTER };
const STONE: Mat = plain(3);
const ZINC: Mat = plain(15);
const IRON: Mat = plain(8);
const BRASS: Mat = Mat { under: WOOD, ..plain(6) };
fn paint(hex: u32) -> Mat {
    coat(hex, COATED)
}
fn coat(hex: u32, under: f64) -> Mat {
    Mat { kind: 11, layer: 0, paint: Some(color(hex)), tile: None, under }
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
    Mat { kind: 13, layer: 0, paint: None, tile: Some(t as u32 + 1), under: 0. }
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
        let mut finish = (m.under < 0.).then_some(m.under);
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
    /// A squared member with its outer edges taken off, so that they catch the light:
    /// `ends` is whether it stops at the top and bottom, `sides` at left and right.
    fn member(&mut self, [l, b, r, t]: R, [z0, z1]: [f64; 2], m: Mat, sides: bool, ends: bool) {
        if r < l + 1e-3 || t < b + 1e-3 {
            return;
        }
        let c = (0.007f64).min((r - l) * 0.2).min((t - b) * 0.2).min((z1 - z0) * 0.4);
        let c = if c < 0.002 { 0. } else { c };
        let (x, y) = (if sides { c } else { 0. }, if ends { c } else { 0. });
        let (il, ir, ib, it, z) = (l + x, r - x, b + y, t - y, z1 - c);
        self.front([il, ib, ir, it], z1, m, 1.);
        if sides {
            self.plus(r, [b, t], [z0, z], m, 0.84);
            self.minus(l, [b, t], [z0, z], m, 0.84);
        }
        if ends {
            self.above([l, r], t, [z0, z], m, 0.97);
            self.below([l, r], b, [z0, z], m, 0.66);
        }
        if c > 0. {
            if sides {
                self.quad([[ir, ib, z1], [r, b, z], [r, t, z], [ir, it, z1]], m, 1.);
                self.quad([[l, b, z], [il, ib, z1], [il, it, z1], [l, t, z]], m, 1.);
            }
            if ends {
                self.quad([[il, it, z1], [ir, it, z1], [r, t, z], [l, t, z]], m, 1.);
                self.quad([[l, b, z], [r, b, z], [ir, ib, z1], [il, ib, z1]], m, 0.86);
            }
        }
    }
    fn block(&mut self, r: R, z: [f64; 2], m: Mat) {
        self.member(r, z, m, true, true);
    }
    fn post(&mut self, r: R, z: [f64; 2], m: Mat) {
        self.member(r, z, m, true, false);
    }
    fn rail(&mut self, r: R, z: [f64; 2], m: Mat) {
        self.member(r, z, m, false, true);
    }
    /// A sloping strip all round the inside of an opening: putty, glazing bead or the
    /// moulding round a panel. It runs from `z0` at the edge to `z1`, `w` further in.
    fn bead(&mut self, [l, b, r, t]: R, w: f64, [z0, z1]: [f64; 2], m: Mat) {
        if r - l < w * 2.5 || t - b < w * 2.5 {
            return;
        }
        let (il, ib, ir, it) = (l + w, b + w, r - w, t - w);
        self.quad([[l, b, z0], [il, ib, z1], [il, it, z1], [l, t, z0]], m, 0.86);
        self.quad([[ir, ib, z1], [r, b, z0], [r, t, z0], [ir, it, z1]], m, 0.86);
        self.quad([[il, it, z1], [ir, it, z1], [r, t, z0], [l, t, z0]], m, 0.72);
        self.quad([[l, b, z0], [r, b, z0], [ir, ib, z1], [il, ib, z1]], m, 0.97);
    }
    /// A moulding along the front, from the profile's lowest point up, closed at its ends.
    fn mould(&mut self, [l, r]: [f64; 2], profile: &[V], m: Mat) {
        for p in profile.windows(2) {
            let ([y0, z0], [y1, z1]) = (p[0], p[1]);
            let ao = if z1 > z0 + 1e-6 && y1 - y0 < (z1 - z0) * 1.2 { 0.78 } else { 1. };
            self.quad([[l, y0, z0], [r, y0, z0], [r, y1, z1], [l, y1, z1]], m, ao);
            if y1 > y0 + 1e-4 {
                self.quad([[r, y0, z0], [r, y0, 0.], [r, y1, 0.], [r, y1, z1]], m, 0.85);
                self.quad([[l, y0, 0.], [l, y0, z0], [l, y1, z1], [l, y1, 0.]], m, 0.85);
            }
        }
    }
    /// An enamel lamp shade: a cone open below, with its lit inside.
    fn shade(&mut self, [x, y, z]: [f64; 3], [top, foot]: [f64; 2], tall: f64, m: Mat) {
        let at = |i: usize, r: f64, y: f64| {
            let (sin, cos) = (i as f64 * std::f64::consts::TAU / 10.).sin_cos();
            [x + r * cos, y, z + r * sin]
        };
        for i in 0..10 {
            let (p, q) = (i, i + 1);
            self.quad([at(p, foot, y - tall), at(p, top, y), at(q, top, y), at(q, foot, y - tall)], m, 1.);
            self.quad([at(q, foot, y - tall), at(q, top, y - 0.004), at(p, top, y - 0.004), at(p, foot, y - tall)], coat(0xece8dc, COATED), 0.8);
        }
    }
    /// A round bar between two points, six-sided.
    fn tube(&mut self, a: [f64; 3], c: [f64; 3], radius: f64, m: Mat) {
        let d: [f64; 3] = std::array::from_fn(|k| c[k] - a[k]);
        let len = d.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-6);
        let d = d.map(|v| v / len);
        let up = if d[1].abs() < 0.8 { [0., 1., 0.] } else { [1., 0., 0.] };
        let cross = |p: [f64; 3], q: [f64; 3]| {
            [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]]
        };
        let e = cross(d, up);
        let size = e.iter().map(|v| v * v).sum::<f64>().sqrt();
        let e = e.map(|v| v / size);
        let g = cross(d, e);
        let ring = |at: [f64; 3], i: usize| {
            let (sin, cos) = (i as f64 * std::f64::consts::TAU / 6.).sin_cos();
            std::array::from_fn(|k| at[k] + (e[k] * cos + g[k] * sin) * radius)
        };
        for i in 0..6 {
            self.quad([ring(a, i), ring(c, i), ring(c, i + 1), ring(a, i + 1)], m, 0.92);
        }
    }
    /// The four faces lining a hole, looking inwards.
    fn reveal(&mut self, [l, b, r, t]: R, z: [f64; 2], m: Mat) {
        self.plus(l, [b, t], z, m, 0.78);
        self.minus(r, [b, t], z, m, 0.78);
        self.below([l, r], t, z, m, 0.6);
    }
    /// Fills the corners of a square opening down to a flat arch, with its stones if `ring`.
    fn arch(&mut self, [l, r]: [f64; 2], top: f64, rise: f64, [z0, z1]: [f64; 2], m: Mat, ring: bool) {
        let half = (r - l) * 0.5;
        let radius = (half * half + rise * rise) / (2. * rise);
        let (cx, cy) = ((l + r) * 0.5, top - radius);
        let wide = (half / radius).clamp(-1., 1.).asin();
        const N: usize = 12;
        let at = |i: usize, out: f64| {
            let a = wide * (i as f64 / N as f64 * 2. - 1.);
            [cx + a.sin() * (radius + out), cy + a.cos() * (radius + out)]
        };
        for i in 0..N {
            let ([x, y], [u, v]) = (at(i, 0.), at(i + 1, 0.));
            self.quad([[x, y, z1], [u, v, z1], [u, top, z1], [x, top, z1]], m, 1.);
            self.quad([[x, y, z0], [u, v, z0], [u, v, z1], [x, y, z1]], m, 0.62);
            if ring {
                let front = z1 + 0.05;
                let ([p, q], [s, t]) = (at(i, 0.21), at(i + 1, 0.21));
                self.quad([[x, y, front], [u, v, front], [s, t, front], [p, q, front]], m, if i % 2 == 0 { 1. } else { 0.95 });
                self.quad([[x, y, z1], [u, v, z1], [u, v, front], [x, y, front]], m, 0.62);
                self.quad([[p, q, front], [s, t, front], [s, t, z1], [p, q, z1]], m, 0.97);
            }
        }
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
    /// Letters or a panel with real thickness: darker copies of the shape behind its face.
    fn thick(&mut self, r: R, [z0, z1]: [f64; 2], a: &Art, until: u32) {
        let n = ((z1 - z0) / 0.006).round().clamp(1., 6.) as usize;
        for i in 0..n {
            self.art(r, z0 + (z1 - z0) * i as f64 / n as f64, a, 0);
            if let Some(f) = self.faces.last_mut() {
                f.ao = 0.42;
            }
        }
        self.art(r, z1, a, until);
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

/// How many bays a shop takes, by trade: a tobacconist one, a grocer up to five.
fn size(word: i32, key: u32) -> usize {
    let shares: [f64; 5] = if word_is(word, &["POTRAVINY", "BANKA", "DROGERIE", "NÁBYTEK", "ELEKTRO", "SPORT"]) {
        [0.04, 0.24, 0.36, 0.22, 0.14]
    } else if word_is(word, &["RESTAURACE", "PIVNICE", "MÓDA", "KNIHKUPECTVÍ", "KAVÁRNA", "GALERIE", "LÉKÁRNA", "OBUV"]) {
        [0.12, 0.40, 0.32, 0.12, 0.04]
    } else if word_is(word, &["TRAFIKA", "SMĚNÁRNA", "ŠPERKY", "MOBILY", "ZMRZLINA", "MASÁŽE", "KVĚTINY", "HODINY", "ZÁMEČNICTVÍ"]) {
        [0.72, 0.25, 0.03, 0., 0.]
    } else {
        [0.26, 0.46, 0.22, 0.06, 0.]
    };
    let mut at = chance(key, 60);
    1 + shares.iter().position(|s| { at -= s; at < 0. }).unwrap_or(1)
}
/// The bays taken by shops on the map: each spreads from its own over the plain ones beside it.
pub(super) fn claims(shops: &BTreeMap<usize, Mapped>, bays: usize, free: impl Fn(usize) -> bool) -> std::collections::BTreeSet<usize> {
    let mut out = shops.keys().copied().collect::<std::collections::BTreeSet<_>>();
    for (&j, m) in shops {
        let (mut lo, mut hi) = (j, j);
        let want = size(m.word, m.shop);
        // Never up to the door of another shop's bay, so that both keep their own.
        let open = |k: usize, out: &std::collections::BTreeSet<usize>| k < bays && !out.contains(&k) && free(k);
        while hi - lo + 1 < want {
            let up = open(hi + 1, &out);
            let down = lo > 0 && open(lo - 1, &out);
            if up && (!down || (hi - j) <= (j - lo)) {
                hi += 1;
                out.insert(hi);
            } else if down {
                lo -= 1;
                out.insert(lo);
            } else {
                break;
            }
        }
    }
    out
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
    /// The faces of each shop and the height of its floor on the wall.
    pub parts: Vec<(std::ops::Range<usize>, f64)>,
    /// The stretch of wall each shop takes, and its floor.
    pub floors: Vec<([f64; 2], f64)>,
    pub covered: Vec<bool>,
    /// Stretches of pavement edge that must stay clear for customers.
    pub doors: Vec<[f64; 2]>,
    pub boards: Vec<BoardAt>,
    /// Lit windows and how late: 0 until ten or so, 1 past midnight, 2 till morning.
    pub lights: Vec<([f64; 2], u8)>,
    /// Shops modelled whole (shop_front.rs).
    pub whole: Vec<shop_front::Front>,
}
impl Fronts {
    pub fn covers(&self, bay: usize) -> bool {
        self.covered.get(bay).copied().unwrap_or_default()
    }
    pub fn bytes(&self) -> usize {
        self.faces.capacity() * size_of::<Face>()
            + self.parts.capacity() * size_of::<(std::ops::Range<usize>, f64)>()
            + self.floors.capacity() * size_of::<([f64; 2], f64)>()
            + self.faces.iter().map(|f| f.points.capacity() * size_of::<P>()).sum::<usize>()
            + self.whole.iter().map(shop_front::Front::bytes).sum::<usize>()
    }
}

pub(super) struct Row<'a> {
    pub wall: &'a Wall,
    pub width: f64,
    pub bay: f64,
    pub bays: usize,
    pub ground: f64,
    /// Where nought lies on the wall.
    pub floor: f64,
    pub style: usize,
    pub interwar: bool,
    pub seed: f64,
    /// Pipes, meter doors and number plates already on this wall.
    pub busy: &'a [[f64; 2]],
}
/// A shop on the map: its window interior, trade, number and lettered name.
#[derive(Clone, Copy)]
pub(super) struct Mapped {
    pub stock: i32,
    pub word: i32,
    pub shop: u32,
    pub noodles: bool,
    pub name: Option<Name>,
}
/// A mapped name as a piece of the sheet. A lightbox shows its whole board inside the rim,
/// the others only their letters.
fn lettered(name: &Name, word: i32) -> Art {
    let slot = f64::from(name.slot) - 6.;
    let [l, t, r, b] = if name.make == Make::Lightbox { [8., 6., 504., 58.] } else { name.ink };
    let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    Art {
        set: "fascia".into(),
        name: String::new(),
        rect: [slot % 4. * 512. + l, DRAWN + (slot / 4.).floor() * 64. + t, r - l, b - t],
        word,
        words: Vec::new(),
        make: match name.make {
            Make::Painted => "P",
            Make::Lightbox => "L",
            Make::Cut => "C",
            Make::Neon => "N",
        }
        .into(),
        colour: hex(if name.make == Make::Cut { name.letters } else { name.board }),
        stock: -1,
        frost: false,
    }
}
/// A steady number in 0..1 for one choice about one shop.
pub(super) fn chance(key: u32, salt: u32) -> f64 {
    let mut h = key.wrapping_mul(0x9e37_79b1) ^ salt.wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    f64::from(h ^ (h >> 15)) / 4_294_967_296.
}
/// Where a named picture lies on the art sheet.
pub(super) fn picture(name: &str) -> Option<[f64; 4]> {
    ART.iter().find(|a| a.name == name && a.set != "fascia").map(|a| a.rect)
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
pub(in crate::building_close) fn closing(word: i32, key: u32) -> u32 {
    let r = chance(key, 40);
    if word_is(word, &["PIVNICE", "BAR"]) {
        if r < 0.2 { ALWAYS } else { 26 }
    } else if word_is(word, &["RESTAURACE", "BISTRO"]) {
        22 + (r * 3.) as u32
    } else if word_is(word, &["POTRAVINY"]) {
        [21, 22, 23, 24, ALWAYS][(r * 5.) as usize]
    } else if word_is(word, &["KAVÁRNA", "TRAFIKA", "VINOTÉKA", "KOSMETIKA", "SMĚNÁRNA", "ZMRZLINA"]) {
        19 + (r * 4.) as u32
    } else if r < 0.08 {
        // A few leave the window lit for passers-by.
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
    mapped: Option<Mapped>,
    /// Whether the wall goes on without a shop towards lower and greater x.
    free: [bool; 2],
}

#[cfg(test)]
thread_local! {
    /// Bays of every shop built, and whether the map names it.
    pub(in crate::building_close) static WIDTHS: std::cell::RefCell<Vec<(usize, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// `displays` are mapped shops by bay.
pub(super) fn plan(
    row: &Row,
    displays: &BTreeMap<usize, Mapped>,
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
        let own = (row.seed as u32) * 64 + j as u32 + (row.width * 8.) as u32 * 65536;
        let mut n = (chance(own, 1) * f64::from(COMMON.iter().map(|c| c.1).sum::<u32>())) as u32;
        let trade = word(
            COMMON
                .iter()
                .find(|c| {
                    let hit = n < c.1;
                    n = n.wrapping_sub(c.1);
                    hit
                })
                .map_or("MÓDA", |c| c.0),
        );
        // The shops of the map come first; the bays left between them are let to others.
        let end = (j..row.bays).find(|&k| !shop(k)).unwrap_or(row.bays);
        let mut anchors = displays.range(j..end);
        let anchor = anchors.next();
        let next = anchors.next().map_or(end, |n| n.0 - (n.0 - anchor.map_or(j, |a| *a.0) - 1) / 2);
        let (count, mapped) = match anchor {
            Some((&k, m)) => {
                let want = size(m.word, m.shop);
                if k - j < want {
                    (want.max(k - j + 1).min(next - j), Some(m))
                } else {
                    (size(trade, own).min(k - (want - 1) / 2 - j), None)
                }
            }
            None => (size(trade, own).min(end - j), None),
        };
        let count = count.min((15. / row.bay) as usize).max(1);
        let free = [j == 0 || !shop(j - 1), j + count >= row.bays || !shop(j + count)];
        let unit = match mapped {
            Some(&m) => Unit {
                from: j,
                count,
                key: if m.shop == 0 { own } else { m.shop },
                word: m.word,
                open: true,
                mapped: Some(m),
                free,
            },
            None => Unit { from: j, count, key: own, word: trade, open: chance(own, 2) > 0.11, mapped: None, free },
        };
        meter.tick(64 + row.wall.input.len() * 24)?;
        if let Some(sign) = build(row, &unit, last, &mut out) {
            last = sign;
            out.covered[j..j + count].fill(true);
            #[cfg(test)]
            WIDTHS.with_borrow_mut(|w| w.push((count, mapped.is_some())));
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

/// A mapped name on a board hung from the wall: across it when short, upright when long.
fn name_board(b: &mut Build, n: &Name, x: f64, ceiling: f64, until: u32) {
    let c = |v: [u8; 3]| u32::from(v[0]) << 16 | u32::from(v[1]) << 8 | u32::from(v[2]);
    let [il, it, ir, ib] = n.ink;
    let slot = f64::from(n.slot) - 6.;
    let (u, v) = (slot % 4. * 512., DRAWN + (slot / 4.).floor() * 64.);
    let (u0, u1) = ((u + il) / SHEET[0], (u + ir) / SHEET[0]);
    let (v0, v1) = ((v + ib) / SHEET[1], (v + it) / SHEET[1]);
    let aspect = (ir - il) / (ib - it);
    let upright = aspect > 5.2;
    let (long, short) = if upright { ((0.16 * aspect).min(1.25), 0.05) } else { (0.56, 0.06) };
    let tall = long / aspect;
    let (deep, high) = if upright { (tall + short * 2., long + 0.14) } else { (long + 0.12, tall + short * 2.) };
    let (z0, z1) = (0.16, 0.16 + deep);
    let y0 = (ceiling - high - 0.08).max(2.35);
    let body = coat(c(n.board), COATED);
    b.member([x - 0.022, y0, x + 0.022, y0 + high], [z0, z1], body, true, true);
    let (cy, cz) = (y0 + high * 0.5, (z0 + z1) * 0.5);
    for side in [1., -1.] {
        // Along the lettering and up it, as seen by somebody facing this side.
        let place = |a: f64, h: f64, u: f64, v: f64| {
            // Upright lettering reads upwards, so its top is on the left.
            let (y, z) = if upright { (cy + a, cz - side * h) } else { (cy + h, cz + side * a) };
            let mut p = P::new(x + side * 0.0235, y, z);
            p.uv = Some([u, v]);
            p
        };
        let (a, h) = (long * 0.5, tall * 0.5);
        let mut face = vec![place(-a, -h, u0, v0), place(a, -h, u1, v0), place(a, h, u1, v1), place(-a, h, u0, v1)];
        // Seen from the street the wall runs the other way, which turns the winding round.
        let [p, q, s] = [face[0], face[1], face[2]];
        let normal = (q.y - p.y) * (s.z - p.z) - (q.z - p.z) * (s.y - p.y);
        if normal * side < 0. {
            face.reverse();
        }
        b.sign(face, until);
    }
    b.block([x - 0.03, y0 + 0.03, x + 0.03, y0 + high - 0.03], [0., 0.008], IRON);
    for y in [y0 + 0.07, y0 + high - 0.07] {
        b.tube([x, y, 0.], [x, y, z0 + 0.01], 0.011, IRON);
    }
}
fn mid_y(r: R) -> f64 {
    (r[1] + r[3]) * 0.5
}
fn kick_brass(kind: Kind) -> bool {
    matches!(kind, Kind::Timber | Kind::Stone)
}

/// The wall round a shop's openings with its plinth and cornice. Nothing of the plinth is
/// left within `band` of them.
fn round_wall(b: &mut Build, row: &Row, [x0, x1]: [f64; 2], openings: &[[f64; 2]], top: f64, band: f64) {
    let panel = row.style == 3;
    let around = if row.style < 2 { RULED } else { PLASTER };
    let mut from = x0;
    let mut piers = Vec::new();
    for (i, &[l, r]) in openings.iter().enumerate() {
        b.front([from, 0., l, row.ground], 0., around, 1.);
        b.front([l, top, r, row.ground], 0., around, 1.);
        piers.push([if i == 0 { x0 } else { from + band }, l - band]);
        from = r;
    }
    b.front([from, 0., x1, row.ground], 0., around, 1.);
    piers.push([from + band, x1]);
    let plinth: &[V] = if panel {
        &[[0.01, 0.002], [0.025, 0.035], [0.33, 0.035], [0.35, 0.002]]
    } else {
        &[[0.01, 0.002], [0.04, 0.057], [0.47, 0.057], [0.50, 0.071], [0.54, 0.071], [0.57, 0.003]]
    };
    for side in piers {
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
}
/// Down the slope from the door the shop stands on a course of granite that reaches the
/// pavement.
fn step_down(b: &mut Build, row: &Row, [x0, x1]: [f64; 2], [dl, dr]: [f64; 2]) {
    for [a, c] in [[x0, dl], [dr, x1]] {
        let low = [a, c].map(|x| row.wall.pavement(x, row.width) - row.floor).into_iter().fold(0., f64::min);
        if low > -0.05 || c - a < 0.05 {
            continue;
        }
        let y = low - 0.12;
        b.front([a, y, c, -0.012], 0.128, STONE, 0.95);
        b.quad([[a, -0.012, 0.128], [c, -0.012, 0.128], [c, 0., 0.116], [a, 0., 0.116]], STONE, 1.);
        b.above([a, c], 0., [-0.3, 0.116], STONE, 0.9);
        b.plus(c, [y, 0.], [0., 0.128], STONE, 0.84);
        b.minus(a, [y, 0.], [0., 0.128], STONE, 0.84);
    }
}
impl Fronts {
    /// Puts a shop on the wall, at the height of its floor.
    fn stand(&mut self, mut b: Build, row: &Row, ends: [f64; 2]) {
        let from = self.faces.len();
        self.faces.append(&mut b.faces);
        self.parts.push((from..self.faces.len(), row.floor));
        self.floors.push((ends, row.floor));
    }
}
/// Which modelled front a shop gets: a noodle bar on the map by its name, an invented one by
/// what its sign promises; bookshops and pharmacies only where the map has them.
fn modelled(unit: &Unit, name: &Art) -> Option<shop_front::Trade> {
    use shop_front::Trade;
    match unit.mapped {
        Some(m) if m.shop > 0 => {
            if m.noodles {
                Some(Trade::Noodles)
            } else if word_is(unit.word, &["KNIHKUPECTVÍ"]) {
                Some(Trade::Books)
            } else {
                word_is(unit.word, &["LÉKÁRNA"]).then_some(Trade::Pharmacy)
            }
        }
        _ => name.name.contains("ASIJSKÉ").then_some(Trade::Noodles),
    }
}
/// A shop modelled whole, with the wall that is left around it.
fn whole(row: &Row, unit: &Unit, trade: shop_front::Trade, name: &Art, mapped: Option<Name>, span: V, ceiling: f64, out: &mut Fronts) -> Option<shop_front::Front> {
    // It takes two bays; a wider shop is built below.
    if unit.count > 2 {
        return None;
    }
    let until = mapped.map_or_else(|| closing(unit.word, unit.key), |n| n.closes);
    let letters = mapped.filter(|n| n.make != Make::Lightbox);
    let mut sign = name.rect;
    if let Some(n) = &letters {
        // The whole slot, so that the letters keep their proportions on the board.
        sign = [sign[0] - n.ink[0], sign[1] - n.ink[1], 512., 64.];
    }
    let mut front = shop_front::build(&shop_front::Order {
        trade,
        key: unit.key,
        span,
        ceiling,
        until,
        sign,
        board: letters.map(|n| n.board),
        last: out.whole.last().map(|f| f.guests),
    })?;
    let [l, b, r, t] = front.hole;
    if ![l - 0.1, (l + r) * 0.5, r + 0.1].iter().all(|&x| [b + 0.06, 1.2, t, ceiling].iter().all(|&y| on_wall(row.wall, x, y + row.floor))) {
        return None;
    }
    let mut build = Build::default();
    let ends = [unit.from as f64 * row.bay, (unit.from + unit.count) as f64 * row.bay];
    round_wall(&mut build, row, ends, &[[l, r]], t, shop_front::SURROUND);
    step_down(&mut build, row, ends, front.door);
    front.floor = row.floor;
    out.stand(build, row, ends);
    if until > 20 {
        out.lights.push(([l + 0.05, r - 0.05], if until == ALWAYS { 2 } else { u8::from(until > 23) }));
    }
    out.doors.push([front.door[0] - 0.12, front.door[1] + 0.12]);
    Some(front)
}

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
    let invented = candidates
        .iter()
        .find(|(_, a)| {
            at -= weight(a);
            at <= 0.
        })
        .or(candidates.last())
        .copied();
    // The map's own name always comes before an invented one.
    let mapped = unit.mapped.and_then(|m| m.name);
    let own = mapped.map(|n| lettered(&n, unit.word));
    let (index, name) = match &own {
        Some(a) => (usize::MAX, a),
        None => invented?,
    };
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
    let pavement = |x: f64| row.wall.pavement(x, row.width);
    // Stand clear of whatever else hangs on this wall.
    let margin = match kind {
        Kind::Timber => 0.17,
        Kind::Aluminium | Kind::Modern => 0.12,
        Kind::Plaster => 0.30,
        Kind::Stone => 0.42,
    };
    let clear = |[l, r]: [f64; 2]| {
        let (mut l, mut r) = (l, r);
        for &[a, b] in row.busy {
            if b + 0.05 < l || a - 0.05 > r {
                continue;
            }
            if (a + b) * 0.5 < (l + r) * 0.5 { l = l.max(b + 0.12) } else { r = r.min(a - 0.12) }
        }
        [l, r]
    };
    // One wide opening, or several with piers of the house's own wall between them.
    let spread = match kind {
        Kind::Aluminium | Kind::Modern => [0.80, 0.55, 0.25],
        _ => [0.60, 0.22, 0.],
    };
    let whole_width = unit.count == 1 || unit.count < 5 && chance(key, 61) < spread[unit.count - 2];
    let mut openings = Vec::<[f64; 2]>::new();
    if whole_width {
        openings.push(clear([x0 + margin, x1 - margin]));
    } else {
        let pier = margin + 0.14;
        let mut k = 0;
        while k < unit.count {
            let rest = unit.count - k;
            let n = if unit.count > 2 && rest > 1 && chance(key, 62 + k as u32) < 0.42 { 2 } else { 1 };
            let (a, c) = (x0 + k as f64 * row.bay, x0 + (k + n) as f64 * row.bay);
            openings.push(clear([a + if k == 0 { margin } else { pier }, c - if rest == n { margin } else { pier }]));
            k += n;
        }
        openings.retain(|o| o[1] - o[0] > 1.35);
    }
    if openings.iter().all(|o| o[1] - o[0] < 2.) {
        return None;
    }
    let (l, r) = (openings[0][0], openings[openings.len() - 1][1]);
    // The door: anywhere on the level, at the upper end where the street climbs.
    let fall = {
        let y = openings.iter().flatten().map(|&x| pavement(x));
        y.clone().fold(f64::NEG_INFINITY, f64::max) - y.fold(f64::INFINITY, f64::min)
    };
    let double = r - l > 4.6 && chance(key, 11) < if unit.count > 2 { 0.6 } else { 0.35 };
    let mut places = Vec::new();
    for (i, &[a, c]) in openings.iter().enumerate() {
        let dw = if double && c - a > 2.3 { 1.5 } else { 0.98 };
        if c - a < dw + 0.1 {
            continue;
        }
        for place in [0, 1, 2] {
            if place == 1 && c - a < 4. && (c - a - dw > 0.5) {
                continue;
            }
            places.push((i, dw, [a + 0.04, (a + c - dw) * 0.5, c - dw - 0.04][place]));
        }
    }
    let door = if fall > 0.3 {
        places.iter().copied().max_by(|a, b| pavement(a.2 + a.1 * 0.5).total_cmp(&pavement(b.2 + b.1 * 0.5)))?
    } else {
        *places.get((chance(key, 12) * places.len() as f64) as usize)?
    };
    let (entrance, dw, dl) = door;
    let dr = dl + dw;
    // The shop's floor lies at the pavement by its door.
    let floor = pavement((dl + dr) * 0.5).clamp(-2.6, 0.8);
    let row = &Row { ground: row.ground - floor, floor, ..*row };
    let cornice = if row.style < 2 { 0.275 } else { 0.13 };
    let ceiling = row.ground - cornice - 0.03;
    if unit.open && fall < 0.25 && let Some(trade) = modelled(unit, name) && let Some(front) = whole(row, unit, trade, name, mapped, clear([x0 + 0.03, x1 - 0.03]), ceiling, out) {
        out.whole.push(front);
        return Some(index as i32);
    }
    let sign_h = ((r - l) / 8.4).clamp(0.30, if row.style < 2 { 0.56 } else { 0.42 });
    let top = (ceiling - sign_h - 0.1).min(match kind {
        Kind::Timber => 3.05,
        Kind::Stone => 2.95,
        _ => 2.85,
    } + (-floor).clamp(0., 1.2) * 0.55);
    if top < 2.15 {
        return None;
    }
    let wide = r - l;
    if !(0..=unit.count * 2)
        .map(|i| l - 0.05 + (wide + 0.1) * i as f64 / (unit.count * 2) as f64)
        .all(|x| [0.06, 1.2, top, ceiling].iter().all(|&y| on_wall(row.wall, x, y + floor)))
    {
        return None;
    }
    let until = if !unit.open { 0 } else { mapped.map_or_else(|| closing(unit.word, key), |n| n.closes) };
    let stock = if !unit.open { 14 } else if name.stock >= 0 { name.stock } else {
        match unit.mapped {
            Some(m) if unit.word < 0 && m.stock >= 0 => m.stock,
            _ => stock_of(unit.word),
        }
    };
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
            (coat(c, WOOD), coat(c, WOOD), 0.055)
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
            coat(choose(&[0xe4e4df, 0xe4e4df, 0x5b3a22, 0x3c4043, 0xe4e4df, 0x274a35], key, 9), PLASTIC),
            PLASTER,
            0.065,
        ),
        Kind::Stone => (coat(choose(&[0x3a2718, 0x23211f, 0x2b3b32, 0x4d3019], key, 9), WOOD), STONE, 0.06),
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
    let band = if matches!(kind, Kind::Stone) { 0.2 } else { 0.0 };
    round_wall(&mut b, row, [x0, x1], &openings, top, band);
    // Old houses keep the arches of their vaulted ground floors.
    let arched = matches!(kind, Kind::Stone | Kind::Plaster)
        && row.style < 2
        && openings.iter().all(|o| o[1] - o[0] < 3.4)
        && chance(key, 63) < if old { 0.6 } else { 0.22 };
    for &[a, c] in &openings {
        b.reveal([a, 0., c, top], [g, 0.], match kind {
            Kind::Timber | Kind::Modern => frame,
            Kind::Stone => STONE,
            Kind::Aluminium => foot,
            Kind::Plaster => PLASTER,
        });
        if arched {
            b.arch([a, c], top, ((c - a) * 0.24).min(0.62), [g + 0.06, 0.], if kind == Kind::Stone { STONE } else if row.style < 2 { RULED } else { PLASTER }, kind == Kind::Stone);
        }
    }

    // ---- Openings: a door and its windows ----
    let double = dw > 1.2;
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
    let glazed = openings.iter().enumerate().flat_map(|(i, &[a, c])| if i == entrance { vec![[a, dl], [dr, c]] } else { vec![[a, c]] });
    let sills = sill;
    for [a, c] in glazed {
        // Uphill of the door the window keeps clear of the pavement.
        let sill = sills.max(pavement(a).max(pavement((a + c) * 0.5)).max(pavement(c)) - floor + 0.16).min(top - 0.9);
        if c - a < 0.35 {
            // A sliver beside the door is closed with the frame's own material.
            b.front([a, 0., c, top], g + 0.03, if kind == Kind::Plaster { PLASTER } else { frame }, 0.95);
            continue;
        }
        // Broad panes in a broad window, so that a long front does not look like a fence.
        let n = ((c - a) / if c - a > step * 3. { step * 1.35 } else { step }).ceil().max(1.);
        let w = (c - a) / n;
        // Base below the glass, with raised panels on timber.
        b.front([a, 0., c, sill], g + 0.05, foot, 0.96);
        // The sill sheds water: it falls outwards and turns down in a lip.
        let (metal, reach) = if kind == Kind::Plaster { (ZINC, 0.235) } else { (frame, 0.085) };
        b.quad([[a, sill, g + reach], [c, sill, g + reach], [c, sill + 0.022, g + 0.02], [a, sill + 0.022, g + 0.02]], metal, 1.);
        b.front([a, sill - 0.022, c, sill], g + reach, metal, 0.94);
        b.below([a, c], sill - 0.022, [g + 0.05, g + reach], metal, 0.55);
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
            let bead = if kind == Kind::Modern { 0.006 } else { 0.014 };
            b.bead(pane, bead, [fz[1] - 0.012, g + 0.004], frame);
            if head.is_some() {
                b.bead([pane[0], pane[3] + plank, pane[2], top - plank], bead, [fz[1] - 0.012, g + 0.004], frame);
            }
            if kind == Kind::Timber {
                // Fielded panels: a moulding sinks round a raised middle.
                let panel = [p + 0.09, 0.15, q - 0.09, sill - 0.08];
                b.bead(panel, 0.018, [g + 0.064, g + 0.051], frame);
                b.rail([p + 0.075, 0.135, q - 0.075, 0.15], [g + 0.05, g + 0.064], frame);
                b.rail([p + 0.075, sill - 0.08, q - 0.075, sill - 0.065], [g + 0.05, g + 0.064], frame);
                b.post([p + 0.075, 0.15, p + 0.09, sill - 0.08], [g + 0.05, g + 0.064], frame);
                b.post([q - 0.09, 0.15, q - 0.075, sill - 0.08], [g + 0.05, g + 0.064], frame);
                b.block([p + 0.16, 0.22, q - 0.16, sill - 0.15], [g + 0.05, g + 0.066], frame);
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
            if (if low { dl - openings[entrance][0] } else { openings[entrance][1] - dr }) > 0.35 {
                cheek([step_y, sill], foot, 0.72, None);
                cheek([sill, top], plain(9), 0.8, Some(pane_value));
            } else {
                cheek([step_y, top], frame, 0.7, None);
            }
        }
    } else {
        b.below([dl, dr], top, [dz - 0.01, g + 0.02], frame, 0.6);
        b.plus(dl, [step_y, top], [dz, g + 0.04], frame, 0.8);
        b.minus(dr, [step_y, top], [dz, g + 0.04], frame, 0.8);
    }
    let leaf_top = 2.12f64.min(top - 0.06);
    // Worn metal nosing on the step and a threshold under the leaf.
    b.block([dl, step_y - 0.004, dr, step_y + 0.006], [g + 0.005, g + 0.056], if old { STONE } else { ZINC });
    b.block([dl + 0.05, step_y, dr - 0.05, step_y + 0.014], [dz - 0.02, dz + 0.06], if kick_brass(kind) { BRASS } else { ZINC });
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
        b.bead(pane, if kind == Kind::Modern { 0.005 } else { 0.013 }, [z - 0.002, dz + 0.004], frame);
        if kick > 0.5 {
            // A lever on a long plate, with its keyhole.
            b.block([hx - 0.021, 0.93, hx + 0.021, 1.17], [z, z + 0.004], metal);
            let turn = if hx > (a + c) * 0.5 { -1. } else { 1. };
            b.tube([hx, 1.1, z], [hx, 1.1, z + 0.052], 0.009, metal);
            b.tube([hx, 1.1, z + 0.048], [hx + turn * 0.115, 1.094, z + 0.048], 0.0085, metal);
            b.block([hx - 0.006, 0.965, hx + 0.006, 0.99], [z + 0.004, z + 0.006], IRON);
            b.block([(a + c) * 0.5 - 0.13, step_y + kick - 0.075, (a + c) * 0.5 + 0.13, step_y + kick - 0.025], [z, z + 0.008], metal);
        } else {
            // A tall pull on two stand-offs, and a cylinder lock under it.
            b.tube([hx, 0.92, z + 0.055], [hx, 1.52, z + 0.055], 0.0135, metal);
            for y in [1.0, 1.44] {
                b.tube([hx, y, z], [hx, y, z + 0.055], 0.008, metal);
            }
            b.block([hx - 0.014, 0.80, hx + 0.014, 0.86], [z, z + 0.007], metal);
        }
        // Hinges on the other side, a closer under the head and a kick strip below.
        let side = if hx > (a + c) * 0.5 { a - 0.004 } else { c + 0.004 };
        for y in [step_y + 0.18, 1.05, leaf_top - 0.22] {
            b.tube([side, y, z + 0.008], [side, y + 0.095, z + 0.008], 0.009, if kind == Kind::Timber { frame } else { metal });
        }
        if n == 0 && kind != Kind::Modern {
            let from = if side < (a + c) * 0.5 { a + 0.06 } else { c - 0.28 };
            b.block([from, leaf_top - 0.075, from + 0.22, leaf_top - 0.02], [z, z + 0.042], ZINC);
            b.tube([from + 0.11, leaf_top - 0.012, z + 0.025], [from + 0.30 * if side < (a + c) * 0.5 { 1. } else { -0.3 }, leaf_top + 0.02, z + 0.06], 0.006, ZINC);
        }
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
            // A pharmacy never sells out or closes down.
            .filter(|a| !(is(&["LÉKÁRNA"]) && ["poster-sleva", "poster-vyprodej"].contains(&a.name.as_str())))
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
    for &[l, r] in &openings {
    match kind {
        Kind::Timber => {
            for (a, c) in [(l - 0.15, l + 0.03), (r - 0.03, r + 0.15)] {
                b.post([a, 0.3, c, top - 0.13], [0., 0.085], frame);
                let shaft = [a + 0.04, 0.42, c - 0.04, top - 0.24];
                b.bead(shaft, 0.012, [0.0862, 0.0762], frame);
                b.block([a - 0.018, 0., c + 0.018, 0.25], [0., 0.112], frame);
                b.mould([a - 0.018, c + 0.018], &[[0.25, 0.112], [0.262, 0.112], [0.285, 0.094], [0.30, 0.085]], frame);
                b.mould(
                    [a - 0.02, c + 0.02],
                    &[
                        [top - 0.15, 0.085], [top - 0.14, 0.098], [top - 0.125, 0.098], [top - 0.11, 0.088], [top - 0.07, 0.09],
                        [top - 0.045, 0.118], [top - 0.012, 0.124], [top, 0.124], [top, 0.],
                    ],
                    frame,
                );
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
                // The shutter rolls into a coated box and runs in rails down both jambs.
                let case = coat(choose(&[0xe4e4df, 0xb9bbb8, 0x6b4a30], key, 21), COATED);
                b.block([l - 0.02, top - 0.02, r + 0.02, top + 0.2], [0., 0.19], case);
                b.rail([l, top - 0.045, r, top - 0.02], [0.05, 0.075], ZINC);
                for (a, c) in [(l, l + 0.055), (r - 0.055, r)] {
                    b.post([a, 0.02, c, top - 0.02], [0.002, 0.032], case);
                    b.front([(a + c) * 0.5 - 0.008, 0.02, (a + c) * 0.5 + 0.008, top - 0.02], 0.0325, IRON, 0.5);
                }
            }
        }
        Kind::Stone => {
            for (a, c) in [(l - 0.2, l), (r, r + 0.2)] {
                b.post([a, 0., c, top], [0., 0.06], STONE);
                b.block([a - 0.02, 0., c + 0.02, 0.5], [0., 0.085], STONE);
            }
            if !arched {
                b.block([l - 0.22, top, r + 0.22, top + 0.2], [0., 0.075], STONE);
            }
        }
    }
    }
    step_down(&mut b, row, [x0, x1], [dl, dr]);

    // ---- The sign ----
    // A long front has it all along, or over its entrance alone.
    let all = [l, r];
    let [l, r] = if openings.len() > 1 && chance(key, 64) < 0.4 && openings[entrance][1] - openings[entrance][0] > 2. { openings[entrance] } else { all };
    let wide = r - l;
    let lift = if kind == Kind::Stone { 0.24 } else if kind == Kind::Plaster && blind { 0.23 } else { 0.03 };
    let low = top + lift;
    let sign_h = sign_h.min(ceiling - low - 0.03);
    let aspect = name.rect[2] / name.rect[3];
    // Loose letters keep a margin of board round them; a printed panel fills it.
    let art_h = if mapped.is_some_and(|n| n.make != Make::Lightbox) { sign_h * 0.62 } else { sign_h };
    let art_w = (art_h * aspect).min(if art_h < sign_h { wide * 0.92 } else { wide });
    let art_low = low + 0.025 + (sign_h - art_w / aspect).max(0.) * 0.5;
    let mid = (l + r) * 0.5;
    let sign_lit = if unit.open { if chance(key, 33) < 0.12 { ALWAYS } else { until } } else { 0 };
    if unit.open && sign_h > 0.2 {
        let band = [l - 0.13, low, r + 0.13, low + sign_h + 0.05];
        let place = [mid - art_w * 0.5, art_low, mid + art_w * 0.5, art_low + art_w / aspect];
        match (name.make.as_str(), kind) {
            ("L", _) => {
                if matches!(kind, Kind::Aluminium | Kind::Modern) {
                    b.block([band[0].max(x0), band[1], band[2].min(x1), band[3]], [0., 0.06], if kind == Kind::Modern { frame } else { foot });
                }
                // An aluminium case: the acrylic sits back inside a lipped frame held by screws.
                let case = paint(if tone > 0.35 { 0x9da1a2 } else { 0x2b2d2f });
                let [a, y0, c, y1] = place;
                b.member([a - 0.012, y0 - 0.012, c + 0.012, y1 + 0.012], [0.03, 0.15], case, true, true);
                b.art([a + 0.008, y0 + 0.008, c - 0.008, y1 - 0.008], 0.1515, name, sign_lit);
                for (y, z) in [(y0 - 0.012, y0 + 0.012), (y1 - 0.012, y1 + 0.012)] {
                    b.rail([a - 0.012, y, c + 0.012, z], [0.148, 0.163], case);
                }
                for x in [a, c] {
                    b.post([x - 0.012, y0, x + 0.012, y1], [0.148, 0.163], case);
                }
                let mut x = a + 0.1;
                while x < c {
                    for y in [y0, y1] {
                        b.block([x - 0.004, y - 0.004, x + 0.004, y + 0.004], [0.162, 0.1655], ZINC);
                    }
                    x += ((c - a - 0.2) / ((c - a) / 0.9).ceil()).max(0.3);
                }
                // Its cable runs up the wall in a conduit.
                let x = c - 0.15;
                b.tube([x, y1 + 0.01, 0.04], [x, (y1 + 0.3).min(row.ground - 0.03), 0.012], 0.009, case);
            }
            ("B", _) => {
                // A printed panel on battens, screwed through its corners.
                b.member(place, [0.012, 0.03], paint(0xb9bbb8), true, true);
                b.art(place, 0.0312, name, 0);
                for x in [place[0] + 0.05, place[2] - 0.05] {
                    for y in [place[1] + 0.04, place[3] - 0.04] {
                        b.block([x - 0.007, y - 0.007, x + 0.007, y + 0.007], [0.03, 0.035], ZINC);
                    }
                }
            }
            ("P", _) => {
                b.block(band, [0., 0.1], coat(hex, WOOD));
                b.mould(
                    [band[0] - 0.05, band[2] + 0.05],
                    &[
                        [band[3] - 0.035, 0.1], [band[3] - 0.02, 0.115], [band[3], 0.12], [band[3] + 0.018, 0.16],
                        [band[3] + 0.03, 0.195], [band[3] + 0.052, 0.2], [band[3] + 0.06, 0.2], [band[3] + 0.075, 0.],
                    ],
                    frame,
                );
                b.art(place, 0.1015, name, sign_lit);
                b.bead([band[0] + 0.012, band[1] + 0.008, band[2] - 0.012, band[3] - 0.037], 0.013, [0.113, 0.1012], frame);
            }
            ("N", _) => {
                b.block(band, [0., 0.08], paint(0x17171b));
                b.art(place, 0.112, name, sign_lit);
                // Glass tube stands off the board on little posts.
                for i in 0..6 {
                    let x = place[0] + (place[2] - place[0]) * (0.2 + 0.12 * f64::from(i));
                    b.tube([x, mid_y(place), 0.08], [x, mid_y(place), 0.11], 0.004, ZINC);
                }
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
                    b.mould(
                        [band[0] - 0.04, band[2] + 0.04],
                        &[[band[3] - 0.02, 0.06], [band[3], 0.075], [band[3] + 0.025, 0.13], [band[3] + 0.045, 0.165], [band[3] + 0.06, 0.17], [band[3] + 0.07, 0.]],
                        frame,
                    );
                }
                b.thick(place, [0.066, 0.092], name, sign_lit);
            }
            _ => b.thick(place, [0.012, 0.042], name, sign_lit),
        }
    }
    // Gooseneck lamps lean over painted and cut-out names.
    let spare = ceiling - (low + sign_h + 0.12);
    if unit.open && matches!(name.make.as_str(), "P" | "C") && !panel && spare > 0.05 && chance(key, 34) < 0.38 {
        let n = (wide / 1.6).round().max(2.) as usize;
        for i in 0..n {
            let x = l + wide * (i as f64 + 0.5) / n as f64;
            let y = low + sign_h + 0.13;
            b.block([x - 0.03, y - 0.05, x + 0.03, y + 0.03], [0., 0.014], IRON);
            let neck = [[y, 0.01], [y + 0.05, 0.10], [y + 0.075, 0.22], [y + 0.05, 0.33], [y - 0.03, 0.40]];
            for p in neck.windows(2) {
                b.tube([x, p[0][0], p[0][1]], [x, p[1][0], p[1][1]], 0.009, IRON);
            }
            b.shade([x, y - 0.03, 0.40], [0.024, 0.085], 0.085, frame);
        }
    }
    let [l, r] = all;
    // ---- Awning ----
    let airy = is(&["KAVÁRNA", "CUKRÁRNA", "ŘEZNICTVÍ", "POTRAVINY", "KVĚTINY", "OVOCE A ZELENINA", "RESTAURACE", "PEKAŘSTVÍ", "VINOTÉKA"]);
    if unit.open && top > 2.72 && !blind && chance(key, 35) < if airy { 0.42 } else { 0.14 } {
        let cloth = [
            [0x2f5a3c, 0xe9e2cc], [0x8e2323, 0xe9e2cc], [0x2b456b, 0xe6e6e0], [0xb98a2f, 0xeee5cd],
            [0x5b5148, 0x5b5148], [0x1f3b2c, 0x1f3b2c], [0x7c1f24, 0x7c1f24], [0xc9bfa5, 0xc9bfa5],
        ][(chance(key, 36) * 8.) as usize];
        for &[l, r] in &openings {
        let (a, c, y, reach) = (l - 0.08, r + 0.08, top - 0.02, 0.95 + 0.35 * chance(key, 37));
        let n = if cloth[0] == cloth[1] { 1 } else { ((c - a) / 0.3).round() as usize };
        let fall = 0.42;
        let edge = (y - fall).max(2.2);
        for i in 0..n {
            let (p, q) = (a + (c - a) * i as f64 / n as f64, a + (c - a) * (i + 1) as f64 / n as f64);
            let m = Mat { kind: 12, layer: 0, paint: Some(color(cloth[i % 2])), tile: None, under: 0. };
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
    }
    // ---- Hanging sign ----
    let blades = ART.iter().filter(|a| a.set == "blade" && a.words.contains(&unit.word)).collect::<Vec<_>>();
    let hang = if is(&["LÉKÁRNA"]) { 0.9 } else if is(&["PIVNICE", "TRAFIKA", "BANKA"]) { 0.65 } else { 0.36 };
    // It hangs where the wall goes on without a shop, so it never hides a neighbour's name.
    let side = match unit.free {
        [true, true] => Some(chance(key, 41) < 0.5),
        [true, false] => Some(true),
        [false, true] => Some(false),
        _ => None,
    };
    if let (Some(n), Some(low_side), false) = (mapped, side, is(&["LÉKÁRNA"])) {
        let often = if is(&["PIVNICE", "RESTAURACE", "KAVÁRNA", "BAR", "VINOTÉKA"]) { 0.7 } else { 0.3 };
        if chance(key, 38) < often {
            let x = if low_side { l - 0.02 } else { r + 0.02 };
            name_board(&mut b, &n, x, ceiling, sign_lit);
        }
    } else if unit.open && !blades.is_empty() && chance(key, 38) < hang
        && let Some(low_side) = side.or(is(&["LÉKÁRNA"]).then_some(true))
    {
        let a = choose(&blades, key, 39);
        let size = 0.44 + 0.1 * chance(key, 44);
        let x = if low_side { l - 0.02 } else { r + 0.02 };
        // A pharmacy's cross hangs clear of its name.
        let beside = if low_side { l - 0.32 } else { r + 0.32 };
        let x = if is(&["LÉKÁRNA"]) && on_wall(row.wall, beside, 2.5) { beside } else { x };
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
        // The case stands a little proud of the picture on both faces.
        for side in [1., -1.] {
            let x = x + side * 0.05;
            let (n, f) = (x - 0.004, x + 0.004);
            for (y0, y1, z0, z1) in [
                (y - 0.006, y + 0.012, z0, z1), (y + size - 0.012, y + size + 0.006, z0, z1),
                (y, y + size, z0 - 0.004, z0 + 0.012), (y, y + size, z1 - 0.012, z1 + 0.004),
            ] {
                if side > 0. { b.plus(f, [y0, y1], [z0, z1], rim, 1.) } else { b.minus(n, [y0, y1], [z0, z1], rim, 1.) }
            }
        }
        b.front([x - 0.05, y, x + 0.05, y + size], z1, rim, 1.);
        b.above([x - 0.05, x + 0.05], y + size, [z0, z1], rim, 1.);
        b.below([x - 0.05, x + 0.05], y, [z0, z1], rim, 0.7);
        b.block([x - 0.035, y + 0.04, x + 0.035, y + size - 0.04], [0., 0.01], IRON);
        for y in [y + 0.09, y + size - 0.09] {
            b.tube([x, y, 0.], [x, y, z0 + 0.01], 0.013, IRON);
            for (dy, dx) in [(0.03, 0.02), (-0.03, -0.02)] {
                b.block([x + dx - 0.007, y + dy - 0.007, x + dx + 0.007, y + dy + 0.007], [0.01, 0.017], ZINC);
            }
        }
    }
    // ---- A chalkboard for food and drink ----
    if unit.open
        && is(&["KAVÁRNA", "PEKAŘSTVÍ", "CUKRÁRNA", "RESTAURACE", "PIVNICE", "BISTRO", "ZMRZLINA"])
        && chance(key, 42) < 0.5
    {
        let x = if (dl + dr) * 0.5 > (l + r) * 0.5 { l + 0.45 } else { r - 0.45 };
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
        for &[l, r] in &openings {
            out.lights.push(([l + 0.1, r - 0.1], if until == ALWAYS { 2 } else { u8::from(until > 23) }));
        }
    }
    out.doors.push([dl - 0.12, dr + 0.12]);
    out.stand(b, row, [x0, x1]);
    Some(index as i32)
}
pub(super) fn chalkboard(b: &BoardAt) -> Vec<Face> {
    kit::chalkboard(b.x, 0.95, b.paint, b.word)
}
#[cfg(test)]
pub(super) mod tests {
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
            foot: Vec::new(),
        }
    }
    #[test]
    fn a_mapped_name_reaches_the_sign() {
        let style = 0;
        let (ground, bay) = (tables().f_ground[style], tables().f_bay[style]);
        let wall = wall(bay as f32 * 2., 12.);
        let row = Row { wall: &wall, width: bay * 2., bay, bays: 2, ground, floor: 0., style, interwar: false, seed: 5., busy: &[] };
        for make in [Make::Painted, Make::Lightbox, Make::Cut, Make::Neon] {
            for (slot, word) in [(6, word("RESTAURACE")), (41, word("POTRAVINY")), (63, -1)] {
                let name = Name { slot, make, ink: [100., 20., 400., 44.], board: [20, 60, 40], letters: [240, 200, 90], closes: 22 };
                let displays = BTreeMap::from([(0, Mapped { stock: 5, word, shop: 77, noodles: false, name: Some(name) })]);
                let shopfront = *tables().shopfronts.iter().next().unwrap();
                let mut meter = Meter { limit: usize::MAX, work: 0, output_bytes: 0, scratch: 0 };
                let out = plan(&row, &displays, &|_, _| shopfront, &mut meter).unwrap();
                assert!(out.covered[0]);
                let i = f64::from(slot - 6);
                let (left, top) = (i % 4. * 512., DRAWN + (i / 4.).floor() * 64.);
                let mut across = [f64::INFINITY, f64::NEG_INFINITY];
                for f in out.faces.iter().filter(|f| f.kind == 13 && f.finish.is_some_and(|v| v > -33.)) {
                    for p in &f.points {
                        let [u, v] = p.uv.unwrap();
                        let (u, v) = (u * SHEET[0], v * SHEET[1]);
                        if v > DRAWN {
                            assert!(u >= left && u <= left + 512. && v >= top && v <= top + 64., "another shop's name");
                            across = [across[0].min(u - left), across[1].max(u - left)];
                        }
                    }
                }
                assert!(across[0] < 101. && across[1] > 399., "{make:?} in slot {slot} shows its whole name");
            }
        }
    }
    #[test]
    fn every_trade_and_style_makes_a_sound_front() {
        let mut most = 0;
        let mut built = 0;
        for style in 0..5 {
            let ground = tables().f_ground[style];
            let bay = tables().f_bay[style];
            for bays in 1..=5 {
                let width = bay * bays as f64;
                let wall = wall(width as f32, 12.);
                for word in -1..38 {
                    for n in 0..12u32 {
                        let row = Row { wall: &wall, width, bay, bays, ground, floor: 0., style, interwar: false, seed: 5., busy: &[] };
                        let unit = Unit { from: 0, count: bays, key: n * 7919 + 3, word, open: n != 5, mapped: None, free: [true, n % 2 == 0] };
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
        assert!(built > 8000 && most < 2200, "{built} {most}");
    }
    /// Five shops of one to five bays side by side for the review catalogue, as triangles of
    /// position, colour, surface and façade.
    pub(in crate::building_close) fn samples() -> Vec<f32> {
        let style = 0;
        let (ground, bay) = (tables().f_ground[style], tables().f_bay[style]);
        let mut words = Vec::new();
        let mut from = 0.;
        for (bays, trade, key) in [(1, "TRAFIKA", 5), (2, "KVĚTINY", 12), (3, "KAVÁRNA", 21), (4, "KNIHKUPECTVÍ", 8), (5, "POTRAVINY", 33)] {
            let width = bay * bays as f64;
            let mut wall = wall(width as f32, 12.);
            wall.foot = (0..=bays).map(|i| -0.09 * i as f32).collect();
            let row = Row { wall: &wall, width, bay, bays, ground, floor: 0., style, interwar: false, seed: 5., busy: &[] };
            let mut out = Fronts::default();
            let unit = (0..40)
                .map(|n| Unit { from: 0, count: bays, key: key + n * 7919, word: word(trade), open: true, mapped: None, free: [true, true] })
                .find(|unit| {
                    out = Fronts::default();
                    // Some of each layout.
                    build(&row, unit, -1, &mut out).is_some() && out.whole.is_empty() && (bays < 3 || out.lights.len() == [0, 0, 0, 2, 3, 3][bays])
                });
            if unit.is_none() {
                continue;
            }
            let (faces, floor) = (&out.faces, out.floors[0].1);
            for f in faces {
                for i in 1..f.points.len() - 1 {
                    for p in [f.points[0], f.points[i], f.points[i + 1]] {
                        let paint = p.uv.map(|[u, v]| [u, v, 0.]).or(f.paint).unwrap_or([0.55, 0.47, 0.33]);
                        words.extend([-(from + p.x), p.y + floor, p.z].map(|v| v as f32));
                        words.extend(paint.map(|v| v as f32));
                        words.extend([f.layer as f32, (f.ao * p.light) as f32, f.kind as f32, f.finish.unwrap_or(p.z) as f32, p.x as f32, p.y as f32]);
                    }
                }
            }
            from += width + 0.6;
        }
        words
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
                let row = Row { wall: &wall, width, bay, bays: 2, ground, floor: 0., style, interwar: false, seed: 5., busy: &[] };
                let unit = Unit { from: 0, count: 2, key: n as u32 * 7919 + 11, word, open: n != 6 || style != 2, mapped: None, free: [true, true] };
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
