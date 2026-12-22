//! What the solids of a cell shade. The sun map covers whole streets, so a
//! moulding of a few centimetres never shows in it. Instead each kind of cell
//! has a short list of boxes, recorded as its solids are built, and
//! native_relief.wgsl follows the ray to the sun through them.
use super::*;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// A box on the wall. With a grade its two level edges rise that much per metre.
#[derive(Clone, Copy, Debug)]
pub struct Caster {
    pub x: V,
    pub y: V,
    pub z: f64,
    pub grade: f64,
}
/// Entries in the shader's table, 16 bytes each.
pub const ENTRIES: usize = 4000;
const BOXES: usize = 10;
/// Storey heights are grouped; a list's boxes slide with the height within one.
const HEIGHTS: usize = 3;

impl Faces {
    /// Records the parts of a profile that stand out as one or two boxes.
    pub(super) fn cast_profile(&mut self, p: Profile, x: V, turned: f64, grade: f64) {
        let high = p.iter().map(|q| q[1]).fold(0., f64::max);
        if high < 0.018 || x[1] - x[0] + 2. * turned * high < 0.05 {
            return;
        }
        let band = |z: f64, top: f64| {
            let mut y = [f64::INFINITY, f64::NEG_INFINITY];
            for q in p.iter().filter(|q| q[1] >= z && q[0] <= top) {
                y = [y[0].min(q[0]), y[1].max(q[0])];
            }
            y
        };
        let y = band(high * 0.72, f64::INFINITY);
        self.1.push(Caster { x: [x[0] - turned * high, x[1] + turned * high], y, z: high, grade });
        let below = p.iter().filter(|q| q[0] < y[0] - 0.004).map(|q| q[1]).fold(0., f64::max);
        if below > 0.03 {
            let low = band(below * 0.6, y[0]);
            if y[0] - low[0] > 0.03 {
                self.1.push(Caster { x: [x[0] - turned * below, x[1] + turned * below], y: [low[0], y[0]], z: below, grade });
            }
        }
    }
    pub(super) fn cast_box(&mut self, [l, b, r, t]: [f64; 4], z: f64) {
        if z > 0.018 && r - l > 0.05 && t - b > 0.02 {
            self.1.push(Caster { x: [l, r], y: [b, t], z, grade: 0. });
        }
    }
    /// The line of a gable or an eyebrow, in at most four straight pieces.
    pub(super) fn cast_raking(&mut self, p: Profile, line: &[V]) {
        let n = line.len() - 1;
        let pieces = n.min(4);
        for i in 0..pieces {
            let (a, b) = (line[i * n / pieces], line[(i + 1) * n / pieces]);
            let grade = (b[1] - a[1]) / (b[0] - a[0]);
            let base = a[1] - grade * a[0];
            let moved: Vec<V> = p.iter().map(|q| [q[0] + base, q[1]]).collect();
            self.cast_profile(&moved, [a[0], b[0]], 0., grade);
        }
    }
}
struct List {
    open: [f64; 4],
    front: f64,
    plane: f64,
    height: f64,
    /// Each box, and how far its two edges move per metre of storey height.
    boxes: Vec<(Caster, V)>,
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    set: u8,
    layer: u16,
    row: u8,
    height: u8,
}
pub struct Bank {
    pub values: Vec<[u32; 4]>,
    lists: BTreeMap<Key, u16>,
}
fn row_class(row: usize) -> u8 {
    if row <= 2 { row as u8 } else { 3 + ((row + 1) % 2) as u8 }
}
fn factor(bin: usize) -> f64 {
    0.8 + 0.45 * (bin as f64 + 0.5) / HEIGHTS as f64
}
/// The list a cell's faces refer to, counted from one; 0 for none.
pub fn list(set: Set, style: usize, layer: usize, row: usize, h: f64) -> usize {
    let height = if row == 0 {
        0
    } else {
        (((h / tables().f_storey[style] - 0.8) / 0.45 * HEIGHTS as f64).floor().max(0.) as usize).min(HEIGHTS - 1) as u8
    };
    let key = Key { set: set.index(), layer: layer as u16, row: row_class(row), height };
    bank().lists.get(&key).map_or(0, |n| *n as usize)
}
/// Marks a cell's faces with their list, walls also with how far they stand out
/// (eighths of a metre, below the whole number); geometry.rs adds the wall's direction.
/// Parts that run along the front have none, but take the trim colour the same way.
pub fn tag(faces: &mut [Face], list: usize) {
    for f in faces {
        let recessed = f.points.iter().all(|p| p.z < -0.03);
        for p in &mut f.points {
            match (f.kind, p.code) {
                (PLASTER, Some(c)) if c[0] >= 200. && list > 0 => p.code = Some([c[0], list as f64 + p.z.clamp(0., 0.06) * 8.]),
                (GLASS, Some(c)) if (300. ..302.).contains(&c[0]) => p.code = Some([c[0] + 2. * list as f64, c[1]]),
                (STUCCO | REVEAL | STONE, None) => p.code = Some([1000. + list as f64, p.z]),
                (PAINT, None) if recessed && list > 0 => p.code = Some([1000. + list as f64, f.finish.unwrap_or(0.)]),
                _ => {}
            }
        }
    }
}
/// A point of an older cell's wall, with the list of its bay.
pub fn shaded(mut p: P, list: usize) -> P {
    if let Some(c) = &mut p.code && c[0] >= 200. && c[0] < 300. {
        c[1] = list as f64;
    }
    p
}
/// Codes that wait for the wall's direction, by kind.
pub fn turn(kind: i32, code: V, normal: DVec3) -> V {
    let step = || {
        let a = normal.x.atan2(normal.z).rem_euclid(std::f64::consts::TAU);
        ((a / std::f64::consts::TAU * 1024.).round() as i64 % 1024) as f64 * 512.
    };
    match kind {
        STUCCO | REVEAL | STONE | PAINT if code[0] >= 1000. => [code[0] + step(), code[1]],
        _ => code,
    }
}
fn build(set: Set, style: usize, look: usize, layer: usize, row: usize, h: f64) -> Option<List> {
    let t = tables();
    let bay = if look == 13 { t.f_mod[13] } else { t.f_bay[style] };
    let ground = t.f_ground[style];
    let mut casters;
    let open;
    let front;
    if row > 0 {
        let c = Cell::new(layer, row, bay, h)?;
        casters = faces(set, &c).1;
        open = c.o;
        front = 0.028;
    } else {
        open = ground::largest(layer, bay, h).unwrap_or([0.; 4]);
        front = set.ground().frame.first().map_or(0., |p| p[1]);
        // A door's cell is an older one; only the ledges across it cast here.
        casters = if ground::takes(layer, h) { ground::faces(&set.ground(), layer, bay, h).1 } else { Vec::new() };
    }
    // Ledges and strips that run past the cell come from the whole front.
    let rows = 7;
    let wall = sample([bay * 3., ground + h * rows as f64 + 0.3], 0.);
    let f = Front::new(&wall, bay * 3., bay, 3, ground, if row > 0 { h } else { t.f_storey[style] }, 37.);
    let module = |_: usize, r: usize| if (r == 0) == (row == 0) { layer } else if r == 0 { t.f_wall[look * 4 + 3] as usize } else { t.f_up[0] as usize };
    let floor = if row > 0 { ground + (row.min(rows - 3) - 1) as f64 * h } else { 0. };
    if row <= rows - 3 {
        for mut c in whole(set, &f, &module).1 {
            if c.y[0] > ground + h * (rows - 1) as f64 - 0.6 || c.grade != 0. {
                continue;
            }
            c.y = c.y.map(|y| y - floor);
            let within = c.x[1] > bay * 0.9 && c.x[0] < bay * 2.1;
            if within && c.y[1] > -0.02 && c.y[0] < h + 0.7 {
                c.x = c.x.map(|x| (x - bay).clamp(-6., 6. + bay));
                casters.push(c);
            }
        }
    }
    let middle = bay * 0.5;
    // What runs to the edge of the bay runs on past it: the next bay is dressed
    // the same way, and its shade must not stop at the line between them.
    for c in casters.iter_mut().filter(|c| c.grade == 0.) {
        if c.x[0] < 0.03 {
            c.x[0] = c.x[0].min(-2.);
        }
        if c.x[1] > bay - 0.03 {
            c.x[1] = c.x[1].max(bay + 2.);
        }
    }
    for c in &mut casters {
        // The level edges of a sloping box are measured at the bay's middle.
        c.y = c.y.map(|y| y + c.grade * middle);
        c.x = c.x.map(|x| x - middle);
    }
    Some(List {
        open: [open[0] - middle, open[1] / h, open[2] - middle, open[3] / h],
        front,
        plane: if row > 0 { set.plane() } else { set.ground().plane },
        height: h,
        boxes: casters.into_iter().map(|c| (c, [0.; 2])).collect(),
    })
}
fn pack(a: f64, b: f64) -> u32 {
    let n = |v: f64| ((v + 8.) / 16. * 65535.).round().clamp(0., 65535.) as u32;
    n(a) | n(b) << 16
}
pub fn bank() -> &'static Bank {
    static BANK: OnceLock<Bank> = OnceLock::new();
    BANK.get_or_init(|| {
        let t = tables();
        let mut unique = BTreeMap::<Vec<[u32; 4]>, u16>::new();
        let mut order = Vec::<Vec<[u32; 4]>>::new();
        let mut lists = BTreeMap::new();
        for style in 0..4 {
            for look in 0..14 {
                // The upper half of the numbers gives panel blocks other windows.
                for composition in 0..if style == 3 { 16 } else { 8 } {
                    let half = (composition / 8) as f64 * 16384.;
                    let facade = style as f64 + (half + look as f64 + ((composition % 8) as f64 + 0.5) / 8.) / 32768.;
                    let Some(set) = set_for(facade) else { continue };
                    let mut layers: Vec<(usize, usize)> = (0..9)
                        .flat_map(|j| (0..=6).map(move |row| (j, row)))
                        .flat_map(|(j, row)| [3, 4, 9].map(|bays| (super::super::module(facade, j.min(bays - 1), row, bays), row)))
                        .collect();
                    layers.sort_unstable();
                    layers.dedup();
                    for (layer, row) in layers {
                        for height in 0..if row == 0 { 1 } else { HEIGHTS } {
                            let key = Key { set: set.index(), layer: layer as u16, row: row_class(row), height: height as u8 };
                            if lists.contains_key(&key) {
                                continue;
                            }
                            let h = if row == 0 { t.f_ground[style] } else { t.f_storey[style] * factor(height) };
                            let row = key.row as usize;
                            let Some(mut list) = build(set, style, look, layer, row, h) else { continue };
                            if row > 0 && let Some(next) = build(set, style, look, layer, row, h + 0.05) {
                                // A cell that drops a part as it grows keeps the plain rule:
                                // what is above the window moves with its head.
                                let same = next.boxes.len() == list.boxes.len();
                                for (i, (c, slide)) in list.boxes.iter_mut().enumerate() {
                                    *slide = if same {
                                        std::array::from_fn(|k| (next.boxes[i].0.y[k] - c.y[k]) / 0.05)
                                    } else if c.y[0] > h * list.open[3] {
                                        [list.open[3]; 2]
                                    } else {
                                        [list.open[1]; 2]
                                    };
                                }
                            }
                            let packed = list.packed();
                            let n = *unique.entry(packed.clone()).or_insert_with(|| {
                                order.push(packed);
                                order.len() as u16
                            });
                            lists.insert(key, n);
                        }
                    }
                }
            }
        }
        // Heads first, so that a list's number finds its head.
        let mut values = Vec::new();
        let mut start = order.len();
        for list in &order {
            let mut head = list[0];
            head[0] |= start as u32;
            values.push(head);
            start += list.len() - 1;
        }
        for list in &order {
            values.extend_from_slice(&list[1..]);
        }
        assert!(values.len() <= ENTRIES && order.len() < 512, "façade relief table: {} entries, {} lists", values.len(), order.len());
        values.resize(ENTRIES, [0; 4]);
        Bank { values, lists }
    })
}
impl List {
    /// The head without its start, then the boxes that shade most.
    fn packed(mut self) -> Vec<[u32; 4]> {
        let weight = |c: &Caster| c.z * (c.x[1] - c.x[0]).min(1.2) * (c.y[1] - c.y[0]).clamp(0.05, 0.6).sqrt();
        self.boxes.sort_by(|a, b| weight(&b.0).total_cmp(&weight(&a.0)));
        self.boxes.truncate(BOXES);
        let part = |v: f64| (v.clamp(0., 1.) * 65535.).round() as u32;
        let mut out = vec![[
            (self.boxes.len() as u32) << 12 | ((self.height / 8. * 65535.).round() as u32) << 16,
            pack(self.open[0], self.open[2]),
            part(self.open[1]) | part(self.open[3]) << 16,
            pack(self.front, self.plane),
        ]];
        for (c, slide) in self.boxes {
            let s = slide.map(|v| (v.clamp(0., 2.) * 127.).round() as u32);
            out.push([pack(c.x[0], c.x[1]), pack(c.y[0], c.y[1]), s[0] | s[1] << 8, pack(c.z, c.grade)]);
        }
        out
    }
}
#[test]
fn every_dressed_cell_has_its_boxes() {
    let bank = bank();
    let used = bank.values.iter().rposition(|v| *v != [0; 4]).unwrap() + 1;
    let lists = *bank.lists.values().max().unwrap();
    println!("façade relief: {lists} lists, {used} of {ENTRIES} entries");
    // The first floor of the Bořivojova set: a pediment, a sill and a surround.
    let h = tables().f_storey[0] * 1.02;
    let n = list(Set::Borivojova78, 0, 49, 1, h);
    assert!(n > 0);
    let head = bank.values[n - 1];
    let (start, count) = ((head[0] & 4095) as usize, (head[0] >> 12 & 15) as usize);
    assert!(count >= 5, "{count}");
    let metres = |v: u32| [f64::from(v & 65535), f64::from(v >> 16)].map(|v| v / 65535. * 16. - 8.);
    let boxes: Vec<_> = bank.values[start..start + count].iter().map(|v| (metres(v[0]), metres(v[1]), metres(v[3]))).collect();
    assert!(boxes.iter().any(|b| b.2[1] > 0.2) && boxes.iter().any(|b| b.2[1] < -0.2), "both slopes of the pediment");
    assert!(boxes.iter().all(|b| b.0[1] > b.0[0] && b.2[0] < 0.6), "{boxes:?}");
}
