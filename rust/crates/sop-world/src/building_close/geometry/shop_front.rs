//! Whole modelled shopfronts, set out from the parts in rust/assets/shop-kit-v1.bin
//! (assets/facades/shop_kit.py, written by shop-kit-export.py). Their surfaces are drawn by
//! rust/shaders/shop_kit.wgsl and the glass and the room behind it by shop_glass.wgsl.
//!
//! A front has its own metres: x to the right as seen from the street, y up from the
//! pavement, z out. The wall's x runs the other way.
use super::*;
use std::{collections::HashMap, io::Read, sync::LazyLock};

const FIELDS: usize = 7;
/// Where the window display ends and the painted room begins, and the middle of that room.
const Z_ROOM: f64 = -0.80;
const ROOM_MIDDLE: f64 = 2.625;
/// The side of the door zone, frame to frame, and the face of the frame.
const DOOR: f64 = 1.02;
const GF: f64 = -0.165;
/// Beyond the opening: its plaster surround with the stone at its foot.
pub(super) const SURROUND: f64 = 0.172;
/// detail.x of everything drawn by the kit's own shaders.
const KIT: f32 = 2000.;
const PANE: f32 = 2030.;
const GLASSWARE: f32 = 2040.;
const ROOM: f32 = 3000.;
/// Layers of shop-layers-v1 that hold a room with its guests: the bistro's three, then one
/// for each other trade.
const ROOMS: [u32; 3] = [12, 13, 14];
const BOOKS_ROOM: u32 = 19;
const PHARMACY_ROOM: u32 = 23;

struct Corner {
    by: [[f32; FIELDS]; 3],
    light: f32,
    uv: [f32; 2],
    normal: [f32; 3],
}
struct Piece {
    mat: usize,
    pictured: bool,
    smooth: bool,
    corners: Vec<Corner>,
}
struct Material {
    name: String,
    id: u8,
    colour: Option<u32>,
    inside: bool,
}
struct Parts {
    mats: Vec<Material>,
    parts: HashMap<String, Vec<Piece>>,
}
static PARTS: LazyLock<Parts> = LazyLock::new(|| {
    let packed: &[u8] = include_bytes!("../../../../../assets/shop-kit-v1.bin");
    let mut data = Vec::new();
    flate2::read::ZlibDecoder::new(packed).read_to_end(&mut data).expect("shop kit");
    assert_eq!(&data[..8], b"SHOPKIT1");
    let mut at = 8;
    let mut take = |n: usize| {
        at += n;
        &data[at - n..at]
    };
    let real = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
    let mats = (0..take(1)[0])
        .map(|_| {
            let n = usize::from(take(1)[0]);
            let name = String::from_utf8(take(n).to_vec()).unwrap();
            let id = take(1)[0];
            let colour = u32::try_from(i32::from_le_bytes(take(4).try_into().unwrap())).ok();
            Material { name, id, colour, inside: take(1)[0] == 1 }
        })
        .collect();
    let parts = (0..take(1)[0])
        .map(|_| {
            let n = usize::from(take(1)[0]);
            let name = String::from_utf8(take(n).to_vec()).unwrap();
            let count = u32::from_le_bytes(take(4).try_into().unwrap());
            let pieces = (0..count)
                .map(|_| {
                    let [mat, corners, flags] = *take(3) else { unreachable!() };
                    let corners = (0..corners)
                        .map(|_| {
                            let by = std::array::from_fn(|_| std::array::from_fn(|_| real(take(4))));
                            let light = f32::from(take(1)[0]) / 255.;
                            let uv = if flags & 1 > 0 { std::array::from_fn(|_| real(take(4))) } else { [0.; 2] };
                            let normal = if flags & 2 > 0 { std::array::from_fn(|_| real(take(4))) } else { [0.; 3] };
                            Corner { by, light, uv, normal }
                        })
                        .collect();
                    Piece { mat: usize::from(mat), pictured: flags & 1 > 0, smooth: flags & 2 > 0, corners }
                })
                .collect();
            (name, pieces)
        })
        .collect();
    Parts { mats, parts }
});
/// Shops on the map that cook Vietnamese food, by print number (assets/facades/shop-cuisine.mjs).
static VIETNAMESE: LazyLock<Vec<u32>> = LazyLock::new(|| {
    #[derive(serde::Deserialize)]
    struct List {
        vietnamese: Vec<u32>,
    }
    serde_json::from_str::<List>(include_str!("../../../../../assets/shop-cuisine-v1.json"))
        .expect("cuisine list")
        .vietnamese
});
pub(super) fn vietnamese(shop: u32) -> bool {
    VIETNAMESE.binary_search(&shop).is_ok()
}

/// The trades that have goods and a room of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Trade {
    Noodles,
    Books,
    Pharmacy,
}

/// Paint and glazed tiles that go together, the tiles in four shades and one odd batch, and
/// the two stripes of the awning. Without tiles the base is panelled timber.
struct Scheme {
    paint: u32,
    tiles: [u32; 5],
    cloth: [u32; 2],
}
const SCHEMES: [Scheme; 5] = [
    Scheme { paint: 0x1d3a2c, tiles: [0x123f33, 0x174a3a, 0x0f3a30, 0x1c5241, 0x34644a], cloth: [0x2a5a3f, 0xd9d0b4] },
    Scheme { paint: 0x4a1d19, tiles: [0x5a1f1b, 0x641f1d, 0x511a18, 0x6b2a24, 0x7d4034], cloth: [0x7a2a24, 0xd6cbb0] },
    Scheme { paint: 0x1f2d3d, tiles: [0xb9b29c, 0xc2baa4, 0xaea791, 0xc6bfab, 0x9c9a86], cloth: [0x2c4358, 0xd2cdbd] },
    Scheme { paint: 0x272523, tiles: [0x1d4650, 0x235059, 0x193e48, 0x2b5a62, 0x476a68], cloth: [0x35332f, 0xc9bfa2] },
    Scheme { paint: 0x5a3a20, tiles: [0x7a4f22, 0x855829, 0x6e451d, 0x8d6233, 0x94784a], cloth: [0x9a5a26, 0xdccfae] },
];

const BOOKS: [Scheme; 2] = [
    Scheme { paint: 0x4a1a1c, tiles: [0; 5], cloth: [0x5a2022, 0x5a2022] },
    Scheme { paint: 0x573a20, tiles: [0; 5], cloth: [0x33443a, 0x33443a] },
];
const PHARMACY: [Scheme; 2] = [
    Scheme { paint: 0x7f8f7e, tiles: [0; 5], cloth: [0; 2] },
    Scheme { paint: 0xcfc7ae, tiles: [0; 5], cloth: [0; 2] },
];

/// What a front has to know of its shop.
pub(super) struct Order {
    pub trade: Trade,
    pub key: u32,
    /// The free stretch of wall, in wall metres, and the underside of the cornice.
    pub span: [f64; 2],
    pub ceiling: f64,
    /// The hour the lights go out, as in `shopfront::closing`; 0 where nobody trades.
    pub until: u32,
    /// The name's place on the art sheet, and its board's colour where that holds only letters.
    pub sign: [f64; 4],
    pub board: Option<[u8; 3]>,
    /// Which of the pictures of guests the shop before this one had.
    pub last: Option<u32>,
}
#[derive(Clone, Copy)]
struct Point {
    at: [f32; 3],
    normal: [f32; 3],
    colour: [f32; 3],
    ao: f32,
}
struct Tri {
    points: [Point; 3],
    layer: f32,
    kind: f32,
    /// Added to the way the wall faces: 10 in the open, 20 behind the glass, or nothing for
    /// the wall's own materials, whose last number is depth.
    side: f32,
}
pub(super) struct Front {
    tris: Vec<Tri>,
    /// The opening in the wall and the door in it, in wall metres.
    pub hole: [f64; 4],
    pub door: [f64; 2],
    pub guests: u32,
}
impl Front {
    pub fn bytes(&self) -> usize {
        self.tris.capacity() * size_of::<Tri>()
    }
}
fn channels(hex: u32) -> [f32; 3] {
    color(hex).map(|v| v as f32)
}
/// What tells one tile from the next, the same as in shop_kit.py.
fn tile_noise(a: usize, b: usize) -> f64 {
    ((a + b) % 1000) as f64 / 1000. - 0.5
}
fn reach(points: &[Point], of: impl Fn(&Point) -> f32) -> [f32; 2] {
    points.iter().map(of).fold([f32::MAX, f32::MIN], |[l, h], v| [l.min(v), h.max(v)])
}
struct Set {
    /// One, then the measures of shop_kit.py: W, T, S, F, H and R.
    size: [f64; FIELDS],
    /// Whether the door is on the right.
    flip: bool,
    until: u32,
    scheme: &'static Scheme,
    tris: Vec<Tri>,
}
impl Set {
    fn width(&self) -> f64 {
        self.size[1]
    }
    fn hour(&self) -> f32 {
        (1 + self.until) as f32 / 100.
    }
    /// Triangles of one flat or smooth piece, corners anticlockwise as seen from outside.
    fn put(&mut self, points: &[Point], [layer, kind, side]: [f32; 3], smooth: bool) {
        for i in 1..points.len().saturating_sub(1) {
            let mut t = [points[0], points[i], points[i + 1]];
            let [a, b, c] = t.map(|p| DVec3::from_array(p.at.map(f64::from)));
            let n = (b - a).cross(c - a);
            if n.length_squared() < 1e-14 {
                continue;
            }
            if !smooth {
                let n = n.normalize().to_array().map(|v| v as f32);
                t.iter_mut().for_each(|p| p.normal = n);
            }
            self.tris.push(Tri { points: t, layer, kind, side });
        }
    }
    /// Turns a piece over where the door is on the right. Lettering keeps its direction.
    fn turn(&self, points: &mut [Point], pictured: bool) {
        if !self.flip {
            return;
        }
        let w = self.width() as f32;
        for p in points.iter_mut() {
            p.at[0] = w - p.at[0];
            p.normal[0] = -p.normal[0];
        }
        points.reverse();
        if pictured {
            let [lo, hi] = reach(points, |p| p.colour[0]);
            points.iter_mut().for_each(|p| p.colour[0] = lo + hi - p.colour[0]);
        }
    }
    /// One part. `picture` is the place on the art sheet of whatever it shows.
    fn part(&mut self, name: &str, picture: Option<[f64; 4]>, board: Option<[u8; 3]>) {
        self.part_at(name, picture, board, 0.);
    }
    /// The same, `aside` metres further from the door.
    fn part_at(&mut self, name: &str, picture: Option<[f64; 4]>, board: Option<[u8; 3]>, aside: f32) {
        let kit = &*PARTS;
        let Some(pieces) = kit.parts.get(name) else { return };
        // Letters and goods move to the other side as they are; everything else turns over.
        let whole = name == "neon" || name.starts_with("goods");
        let size = self.size;
        let place = |c: &Corner| -> [f32; 3] {
            std::array::from_fn(|k| (0..FIELDS).map(|i| f64::from(c.by[k][i]) * size[i]).sum::<f64>() as f32)
        };
        let shift = if whole && self.flip {
            let (lo, hi) = pieces.iter().flat_map(|p| &p.corners).fold((f32::MAX, f32::MIN), |(l, h), c| {
                let x = place(c)[0];
                (l.min(x), h.max(x))
            });
            self.width() as f32 - lo - hi - aside
        } else {
            aside
        };
        let hour = self.hour();
        // Five bits a channel for the board behind loose letters, less than nothing without one.
        let code = board.map_or(-1., |c| {
            let [r, g, b] = c.map(|v| u32::from(v) >> 3);
            (r * 1024 + g * 32 + b) as f32
        });
        for piece in pieces {
            let mat = &kit.mats[piece.mat];
            let ware = mat.name == "goods-glass";
            let mut points = piece
                .corners
                .iter()
                .map(|c| {
                    let mut at = place(c);
                    at[0] += shift;
                    Point { at, normal: c.normal, colour: [c.uv[0], c.uv[1], c.light], ao: c.light }
                })
                .collect::<Vec<_>>();
            if ware || mat.name == "glass" {
                for (p, c) in points.iter_mut().zip(&piece.corners) {
                    // A pane knows its place in the front: the hand marks are by the door.
                    p.colour = if ware { c.normal } else { [p.at[0], p.at[1], 0.] };
                }
                if !whole {
                    self.turn(&mut points, false);
                }
                let (layer, side) = if ware { (GLASSWARE, 20.) } else { (PANE, 10.) };
                self.put(&points, [layer + hour, 9., side], false);
                continue;
            }
            let mut id = mat.id;
            if id == 1 {
                // Brush marks run along the wood.
                let long = |k: usize| {
                    let [l, h] = reach(&points, |p| p.at[k]);
                    h - l
                };
                if long(1) > long(0).max(long(2)) {
                    id = 20;
                }
            }
            // The wall's own render and stone, so that house and shop match.
            let own = match mat.name.as_str() {
                "plaster" => Some([-1., 0., 0.]),
                "stone" => Some([0., 3., 0.]),
                _ => None,
            };
            if let (true, Some([u, v, w, h])) = (piece.pictured, picture) {
                for (p, c) in points.iter_mut().zip(&piece.corners) {
                    let u = u + 0.6 + f64::from(c.uv[0]) * (w - 1.2);
                    let v = v + 0.6 + f64::from(1. - c.uv[1]) * (h - 1.2);
                    p.colour = [(u / shopfront::SHEET[0]) as f32, (v / shopfront::SHEET[1]) as f32, code];
                }
            } else if matches!(id, 19 | 21 | 22) {
                points.iter_mut().for_each(|p| p.ao = 1.);
            } else {
                let c = channels(match mat.name.as_str() {
                    "paint" => self.scheme.paint,
                    "cloth" | "cloth-under" | "hem" => self.scheme.cloth[0],
                    "cloth2" | "cloth2-under" => self.scheme.cloth[1],
                    _ => mat.colour.unwrap_or(0x808080),
                });
                points.iter_mut().for_each(|p| p.colour = c);
            }
            if !whole {
                self.turn(&mut points, piece.pictured && picture.is_some());
            }
            let look = own.unwrap_or([KIT + f32::from(id) + hour, 13., if mat.inside { 20. } else { 10. }]);
            self.put(&points, look, piece.smooth);
        }
    }
    fn flat(&mut self, corners: [[f64; 3]; 4], colour: [f32; 3], ao: f32, look: [f32; 3]) {
        let mut points = corners.map(|p| Point { at: p.map(|v| v as f32), normal: [0.; 3], colour, ao });
        self.turn(&mut points, false);
        self.put(&points, look, false);
    }
    fn tile(&mut self, corners: [[f64; 3]; 4], id: u8, hex: u32, ao: f32) {
        let look = [KIT + f32::from(id) + self.hour(), 13., 10.];
        self.flat(corners, channels(hex), ao, look);
    }
    /// The base below the window: a post by the door and a granite skirting, and over that
    /// glazed tiles or timber panels.
    fn base(&mut self) {
        let (l, r, b, t) = (DOOR + 0.030, self.width(), 0.115, self.size[3] - 0.050);
        let z = GF + 0.022;
        let (x0, x1, face) = (l - 0.014, l + 0.002, z + 0.004);
        let paint = self.scheme.paint;
        self.tile([[x0, 0., face], [x1, 0., face], [x1, t, face], [x0, t, face]], 20, paint, 0.9);
        self.tile([[x0, 0., GF - 0.07], [x0, 0., face], [x0, t, face], [x0, t, GF - 0.07]], 20, paint, 0.6);
        let (y, c, face) = (0.115, 0.006, GF + 0.040);
        for corners in [
            [[l, 0., face], [r, 0., face], [r, y - c, face], [l, y - c, face]],
            [[l, y - c, face], [r, y - c, face], [r, y, face - c], [l, y, face - c]],
            [[l, y, face - c], [r, y, face - c], [r, y, GF - 0.03], [l, y, GF - 0.03]],
            // A low sill covers the ground between it and the face of the wall.
            [[l, 0., 0.030], [r, 0., 0.030], [r, 0.020, 0.026], [l, 0.020, 0.026]],
            [[l, 0.020, 0.026], [r, 0.020, 0.026], [r, 0.020, face], [l, 0.020, face]],
        ] {
            self.flat(corners, [0.; 3], 0.9, [0., 3., 0.]);
        }
        if self.scheme.tiles == [0; 5] {
            self.panels([l, b, r, t], z);
        } else {
            self.stallriser([l, b, r, t], z);
        }
    }
    /// Framed panels with a raised field each, as `panels` of shop-preview.py has them.
    fn panels(&mut self, [l, b, r, t]: [f64; 4], z: f64) {
        let paint = self.scheme.paint;
        let quad = |x0: f64, y0: f64, x1: f64, y1: f64, z: f64| [[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]];
        let (foot, head, stile) = (b + 0.075, t - 0.055, 0.060);
        self.tile(quad(l, b, r, foot, z), 1, paint, 0.9);
        self.tile(quad(l, head, r, t, z), 1, paint, 0.8);
        let count = ((r - l) / 0.62).round().max(1.);
        let step = (r - l - stile) / count;
        for i in 0..=count as usize {
            let x = l + i as f64 * step;
            self.tile(quad(x, foot, x + stile, head, z), 20, paint, 0.9);
        }
        for i in 0..count as usize {
            let x = l + i as f64 * step + stile;
            let ring = |by: f64, z: f64| quad(x + by, foot + by, x + step - stile - by, head - by, z);
            // A moulding into the ground of the panel, and a slope up to its field.
            let rings = [ring(0., z), ring(0.012, z - 0.016), ring(0.030, z - 0.016), ring(0.055, z - 0.004)];
            for (k, two) in rings.windows(2).enumerate() {
                for s in 0..4 {
                    let e = (s + 1) % 4;
                    let id = if s % 2 == 0 { 1 } else { 20 };
                    self.tile([two[0][s], two[0][e], two[1][e], two[1][s]], id, paint, [0.6, 0.65, 0.85][k]);
                }
            }
            self.tile(rings[3], 1, paint, 0.95);
        }
    }
    /// `stallriser` of shop_kit.py: glazed tiles in real joints. How many there are depends on
    /// the width, so it can't be a part.
    fn stallriser(&mut self, [l, b, r, t]: [f64; 4], z: f64) {
        let back = z - 0.0075;
        self.tile([[l, b, back], [r, b, back], [r, t, back], [l, t, back]], 3, 0x8b877b, 0.5);
        let ([wide, tall], joint) = ([0.150, 0.075], 0.003);
        let rows = ((t - b) / (tall + joint)).round().max(1.);
        let high = (t - b) / rows;
        for row in 0..rows as usize {
            let (y0, y1) = (b + row as f64 * high + joint / 2., b + (row + 1) as f64 * high - joint / 2.);
            let mut x = l - if row % 2 == 1 { 0.0765 } else { 0. };
            let mut n = 0;
            while x < r - 0.004 {
                let (x0, x1) = ((l + 0.001).max(x), (r - 0.001).min(x + wide));
                // One has been missing since a delivery of beer.
                if x1 - x0 > 0.012 && (row, n) != (0, 8) {
                    let e = if x1 - x0 > 0.05 { 0.011 } else { 0.004 };
                    let f = z + tile_noise((row * 7 + 3) * 1009, n * 31) * 0.0012;
                    let g = tile_noise((row * 13 + 5) * 907, n * 57) * 0.0008;
                    let odd = matches!((row, n), (3, 4 | 5) | (1, 11));
                    let hex = self.scheme.tiles[if odd { 4 } else { (row * 5 + n * 3) % 4 }];
                    let i = [
                        [x0 + e, y0 + e, f - g],
                        [x1 - e, y0 + e, f + g],
                        [x1 - e, y1 - e, f + g],
                        [x0 + e, y1 - e, f - g],
                    ];
                    let o = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(|[u, v]| [u, v, z - 0.0035]);
                    self.tile(i, 2, hex, 1.);
                    for s in 0..4 {
                        let k = (s + 1) % 4;
                        self.tile([o[s], o[k], i[k], i[s]], 2, hex, 0.8);
                    }
                }
                x += wide + joint;
                n += 1;
            }
        }
    }
}

/// Lays out one shop, or nothing where the wall has no room for it.
pub(super) fn build(order: &Order) -> Option<Front> {
    let key = order.key;
    let free = order.span[1] - order.span[0] - 2. * SURROUND;
    let trade = order.trade;
    // One bay of a Vinohrady wall leaves 2.37 m. Books and medicines need more beside the door.
    if free < if trade == Trade::Noodles { 2.3 } else { 2.45 } {
        return None;
    }
    // The pharmacy's goods would look lost in a wider window.
    let mut wide = free.min(if trade == Trade::Pharmacy { 3.4 } else { 5.2 });
    // Too wide for one pane, too narrow for two.
    if wide > 4. && wide < 4.3 {
        wide = 4.;
    }
    let sign = (wide / 8.2).clamp(0.32, 0.46);
    // Over the opening come the awning's case, the sign and a little wall.
    let top = (order.ceiling - 0.40 - sign).min(3.1);
    if top < 2.62 {
        return None;
    }
    let middle = (order.span[0] + order.span[1]) * 0.5;
    let floor = 0.15;
    let chance = |salt: u32| shopfront::chance(key, salt);
    let mut s = Set {
        size: [1., wide, top, 0.62 + 0.06 * chance(60), floor, sign, 0.95 + 0.25 * chance(61)],
        flip: chance(62) < 0.5,
        until: order.until,
        scheme: {
            let choice: &'static [Scheme] = match trade {
                Trade::Noodles => &SCHEMES,
                Trade::Books => &BOOKS,
                Trade::Pharmacy => &PHARMACY,
            };
            &choice[(chance(63) * choice.len() as f64) as usize]
        },
        tris: Vec::with_capacity(12_000),
    };
    let mut guests = ROOMS[(chance(64) * ROOMS.len() as f64) as usize];
    if Some(guests) == order.last {
        guests = ROOMS[0] + (guests - ROOMS[0] + 1) % ROOMS.len() as u32;
    }
    match trade {
        Trade::Noodles => {}
        Trade::Books => guests = BOOKS_ROOM,
        Trade::Pharmacy => guests = PHARMACY_ROOM,
    }
    let (w, lo, hi) = (wide as f32, floor as f32 - 0.05, top as f32 - 0.04);
    let start = (ROOM_MIDDLE - wide * 0.5) as f32;
    let room = [[0.02, lo], [w - 0.02, lo], [w - 0.02, hi], [0.02, hi]].map(|[x, y]| Point {
        at: [x, y, Z_ROOM as f32],
        normal: [0.; 3],
        colour: [x + start, y, 0.],
        ao: 1.,
    });
    let layer = ROOM + guests as f32 + s.hour();
    s.put(&room, [layer, 9., 20.], false);
    let joinery = if wide > 4. { "joinery2" } else { "joinery" };
    let awning = match wide {
        ..2.8 => "awning-narrow",
        ..=4. => "awning",
        _ => "awning-wide",
    };
    for part in ["opening", joinery, "door", "step", "display", "shutter"] {
        s.part(part, None, None);
    }
    if trade != Trade::Pharmacy {
        s.part(awning, None, None);
    }
    s.base();
    s.part("sign", Some(order.sign), order.board);
    let noodles = trade == Trade::Noodles;
    if noodles {
        s.part("beads", None, None);
        if wide > 3.3 {
            s.part("neon", None, None);
        }
    }
    let goods: &[(&str, f32)] = match trade {
        Trade::Noodles => &[("noodles", 0.)],
        Trade::Books if wide > 4. => &[("books-wide", -0.54), ("books-stationery", 0.97)],
        Trade::Books if wide > 3.1 => &[("books-wide", 0.)],
        Trade::Books => &[("books-new", 0.)],
        Trade::Pharmacy => &[("pharmacy-remedies", 0.)],
    };
    for (name, aside) in goods {
        s.part_at(&format!("goods:{name}"), None, None, *aside);
        s.part_at(&format!("goods-glass:{name}"), None, None, *aside);
    }
    let hours = match (noodles, order.until) {
        (true, 24..) => "hours-late",
        (true, 22..) => "hours-pub",
        // Each says what the lamps do; a shop lit all night only leaves them on.
        (false, 21..=23) => "hours-late",
        (false, 19..=20) => "hours-cafe",
        _ => "hours-shop",
    };
    if let Some(notice) = match trade {
        Trade::Books => Some("poster-divadlo"),
        Trade::Pharmacy => Some("poster-lekarna"),
        Trade::Noodles => None,
    } {
        s.part("print:poster", shopfront::picture(notice), None);
    }
    for (part, art, there) in [
        ("print:hours", hours, true),
        ("print:stickers-cards", "stickers-cards", true),
        ("print:wifi", "wifi", noodles && chance(65) < 0.7),
        ("print:dog", "dog", chance(66) < 0.5),
        ("print:no-icecream", "no-icecream", chance(67) < 0.4),
        ("print:pull", "pull", chance(68) < 0.6),
        ("print:job", "Nabídka práce", noodles && wide > 3. && chance(70) < 0.35),
    ] {
        if there {
            s.part(part, shopfront::picture(art), None);
        }
    }
    let mut tris = s.tris;
    // What is clear comes last: the room, then what stands in the window, then the panes.
    tris.sort_by_key(|t| match t.layer {
        _ if t.kind != 9. => 0,
        ROOM.. => 1,
        GLASSWARE.. => 2,
        _ => 3,
    });
    let (l, r) = (middle - wide * 0.5, middle + wide * 0.5);
    let [near, far] = if s.flip { [wide - DOOR, wide] } else { [0., DOOR] };
    // From the street the wall runs from right to left.
    for p in tris.iter_mut().flat_map(|t| &mut t.points) {
        p.at[0] = (r - f64::from(p.at[0])) as f32;
    }
    // The sign's cable ends where the cornice begins.
    tris.retain(|t| t.points.iter().all(|p| f64::from(p.at[1]) < order.ceiling + 0.02));
    tris.shrink_to_fit();
    Some(Front { tris, hole: [l, 0., r, top], door: [r - far, r - near], guests })
}

impl Output {
    /// Fronts go into the stream whole, by the piece of wall their middle lies on.
    pub(super) fn fronts(&mut self, wall: &Wall, fronts: &[Front]) -> Result<()> {
        for front in fronts {
            let [l, _, r, t] = front.hole;
            let (x, y) = (l + (r - l) * 0.4871, t * 0.5133);
            self.meter.tick(wall.input.len() + front.tris.len() * 6)?;
            let src = wall.input.as_chunks::<3>().0.iter().find(|s| {
                let p = s.map(|v| [f64::from(v.facade[0]), f64::from(v.facade[1])]);
                let c = std::array::from_fn::<_, 3, _>(|i| {
                    let k = (i + 1) % 3;
                    cell::cross([p[k][0] - p[i][0], p[k][1] - p[i][1]], [x - p[i][0], y - p[i][1]])
                });
                c.iter().all(|v| *v >= 0.) || c.iter().all(|v| *v <= 0.)
            });
            let src = src.context("shopfront lies off its wall")?;
            ensure!(
                self.fields[0].len() / 3 + (self.board_faces.len() + front.tris.len()) * 3 <= VERTICES,
                "close complete vertex cap"
            );
            self.meter.bytes(front.tris.len() * 3 * 72)?;
            let [a, b, c] = src.map(|v| v.facade.map(f64::from));
            let (uv, vv) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
            let det = cell::cross(uv, vv);
            ensure!(det.abs() >= 1e-6, "close singular source triangle");
            let [o, u, v] = src.map(|v| DVec3::from_array(v.vertex.position.map(f64::from)));
            let (u, v) = (u - o, v - o);
            let out = u.cross(v).normalize();
            let share = |d: [f64; 2]| [cell::cross(d, vv) / det, cell::cross(uv, d) / det];
            let along = |d: [f64; 2]| {
                let [s, t] = share(d);
                u * s + v * t
            };
            // A metre along the wall and a metre up it.
            let (across, up) = (along([1., 0.]), along([0., 1.]));
            let azimuth = out.x.atan2(out.z) as f32;
            for p in front.tris.iter().flat_map(|t| t.points.map(|p| (t, p))) {
                let (t, p) = p;
                let at = p.at.map(f64::from);
                let d = [at[0] - a[0], at[1] - a[1]];
                let [s, w] = share(d);
                let world = o + across * d[0] + up * d[1] + out * at[2];
                let n = p.normal.map(f64::from);
                let normal = (up * n[1] + out * n[2] - across * n[0]).normalize();
                let blend = |c: [f64; 3]| (c[0] + s * (c[1] - c[0]) + w * (c[2] - c[0])).clamp(0., 1.) as f32;
                self.fields[0].extend(world.to_array().map(|v| v as f32));
                self.fields[1].extend(normal.to_array().map(|v| v as f32));
                self.fields[2].extend(if t.side == 0. {
                    std::array::from_fn(|k| blend(src.map(|v| f64::from(v.vertex.color[k]))))
                } else {
                    p.colour
                });
                self.fields[3].extend([p.at[0], p.at[1], src[0].facade[2], src[0].facade[3]]);
                self.fields[4].push(blend(src.map(|v| f64::from(v.sky))));
                let last = if t.side == 0. { p.at[2] } else { azimuth + t.side };
                self.fields[5].extend([t.layer, p.ao, t.kind, last]);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn order(span: f64, ceiling: f64, key: u32) -> Order {
        Order {
            trade: Trade::Noodles,
            key,
            span: [0., span],
            ceiling,
            until: 23,
            sign: [512., 128., 512., 64.],
            board: None,
            last: None,
        }
    }
    #[test]
    fn a_front_fits_its_wall_and_its_budget() {
        for (span, ceiling) in [(2.66, 4.1), (2.715, 4.095), (2.9, 3.45), (3.3, 3.45), (3.8, 3.8), (4.6, 3.7), (5.6, 4.1), (6.2, 4.1)] {
            for key in 0..12 {
                let f = build(&order(span, ceiling, key)).unwrap_or_else(|| panic!("no front in {span} by {ceiling} m"));
                assert!((8_000..13_000).contains(&f.tris.len()), "{} triangles", f.tris.len());
                assert!(f.door[0] >= f.hole[0] - 1e-6 && f.door[1] <= f.hole[2] + 1e-6);
                let mut rooms = 0;
                for t in &f.tris {
                    rooms += usize::from(t.layer > 2999. && t.kind == 9.);
                    let [a, b, c] = t.points.map(|p| DVec3::from_array(p.at.map(f64::from)));
                    if t.kind != 13. || t.layer < KIT + 18.5 {
                        // The wall's x runs the other way, which turns the winding round.
                        let [x, y, z] = t.points[0].normal.map(f64::from);
                        let seen = (c - a).cross(b - a).normalize().dot(DVec3::new(-x, y, z));
                        assert!(seen > -0.35 || seen.is_nan(), "a face looks into its own body");
                    }
                    for p in t.points {
                        assert!(p.at.iter().chain(&p.normal).chain(&p.colour).all(|v| v.is_finite()));
                        let (across, high) = (-0.35..=span as f32 + 0.35, ceiling as f32 + 0.03);
                        assert!(across.contains(&p.at[0]) && p.at[1] <= high, "{:?}", p.at);
                        assert!((-0.85..1.35).contains(&p.at[2]));
                    }
                }
                assert_eq!(rooms, 2);
            }
        }
        assert!(build(&order(2.6, 4., 1)).is_none(), "too narrow");
        assert!(build(&order(4., 2.9, 1)).is_none(), "too low");
    }
    #[test]
    fn neighbours_have_other_guests() {
        for key in 0..20 {
            let mut o = order(3.6, 4., key);
            let first = build(&o).unwrap().guests;
            o.last = Some(first);
            assert_ne!(build(&o).unwrap().guests, first);
        }
    }
    #[test]
    fn books_and_pharmacies_have_their_own_things() {
        for (trade, room, ware) in [(Trade::Books, BOOKS_ROOM, 21.), (Trade::Pharmacy, PHARMACY_ROOM, 22.)] {
            for (span, ceiling) in [(2.9, 3.45), (3.8, 3.8), (4.6, 3.7), (5.6, 4.1)] {
                for key in 0..12 {
                    let f = build(&Order { trade, until: 18, ..order(span, ceiling, key) }).unwrap();
                    assert!((3_500..13_000).contains(&f.tris.len()), "{} triangles", f.tris.len());
                    let id = |t: &Tri| t.layer.floor();
                    let has = |n: f32| f.tris.iter().any(|t| id(t) == n);
                    assert!(has(KIT + ware) && has(ROOM + room as f32) && !has(KIT + 19.));
                    // No glazed tiles, neon or string of bulbs from the bistro.
                    assert!(!has(KIT + 2.) && !has(KIT + 15.) && !has(KIT + 16.));
                    // The goods stand inside their window, clear of the door.
                    let [door, other] = f.door;
                    for t in f.tris.iter().filter(|t| [KIT + ware, GLASSWARE].contains(&id(t))) {
                        for p in t.points {
                            let x = f64::from(p.at[0]);
                            assert!(x > f.hole[0] && x < f.hole[2] && !(door + 0.02..other - 0.02).contains(&x), "{x}");
                        }
                    }
                }
            }
        }
    }
}
