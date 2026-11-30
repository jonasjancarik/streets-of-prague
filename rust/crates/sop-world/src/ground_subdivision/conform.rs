//! Source conformTerrainEdges, carrying prior subdivision work/peak forward.
use super::{Budget, Error, Limits, Prepared};
use std::{convert::Infallible, mem::size_of};
type Result<T> = std::result::Result<T, Error<Infallible>>;
const EPS: f64 = 1e-7;
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    a: usize,
    b: usize,
    u: u64,
}
#[derive(Clone, Copy)]
struct Entry {
    key: Key,
    id: usize,
}
struct Cuts {
    table: Vec<Entry>,
    len: usize,
}
impl Cuts {
    fn slot(&self, key: Key, b: &mut Budget) -> Result<usize> {
        let h = (key.a as u64).rotate_left(17) ^ (key.b as u64).rotate_left(41) ^ key.u;
        let h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let mut at = ((h ^ (h >> 31)) as usize) & (self.table.len() - 1);
        loop {
            b.take(1)?;
            if self.table[at].key.a == usize::MAX || self.table[at].key == key {
                return Ok(at);
            }
            at = (at + 1) & (self.table.len() - 1);
        }
    }
    fn get(&self, key: Key, b: &mut Budget) -> Result<Option<usize>> {
        if self.table.is_empty() {
            return Ok(None);
        }
        let at = self.slot(key, b)?;
        Ok((self.table[at].key == key).then_some(self.table[at].id))
    }
    fn insert(&mut self, key: Key, id: usize, b: &mut Budget) -> Result<()> {
        if self.len * 2 >= self.table.len() {
            let n = self.table.len().max(8) * 2;
            b.add(n * size_of::<Entry>())?;
            let mut table = Vec::new();
            table.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
            b.add((table.capacity() - n) * size_of::<Entry>())?;
            b.take(n)?;
            table.resize(
                n,
                Entry {
                    key: Key {
                        a: usize::MAX,
                        b: 0,
                        u: 0,
                    },
                    id: 0,
                },
            );
            let old = std::mem::replace(&mut self.table, table);
            b.take(old.len())?;
            for e in old.iter().filter(|e| e.key.a != usize::MAX) {
                let at = self.slot(e.key, b)?;
                self.table[at] = *e;
            }
            let bytes = old.capacity() * size_of::<Entry>();
            drop(old);
            b.release(bytes);
        }
        let at = self.slot(key, b)?;
        self.table[at] = Entry { key, id };
        self.len += 1;
        Ok(())
    }
}
struct Edge {
    vertical: bool,
    normal: f64,
    a: f64,
    b: f64,
    lo: f64,
    hi: f64,
}
fn edge(a: [f64; 3], b: [f64; 3], [x0, y0, x1, y1]: [f64; 4]) -> Option<Edge> {
    let (ax, ay, bx, by) = (a[0], -a[2], b[0], -b[2]);
    if ax as f32 == x0 as f32 && bx as f32 == x0 as f32 {
        Some(Edge {
            vertical: true,
            normal: x0,
            a: ay,
            b: by,
            lo: y0,
            hi: y1,
        })
    } else if ax as f32 == x1 as f32 && bx as f32 == x1 as f32 {
        Some(Edge {
            vertical: true,
            normal: x1,
            a: ay,
            b: by,
            lo: y0,
            hi: y1,
        })
    } else if ay as f32 == y0 as f32 && by as f32 == y0 as f32 {
        Some(Edge {
            vertical: false,
            normal: y0,
            a: ax,
            b: bx,
            lo: x0,
            hi: x1,
        })
    } else if ay as f32 == y1 as f32 && by as f32 == y1 as f32 {
        Some(Edge {
            vertical: false,
            normal: y1,
            a: ax,
            b: bx,
            lo: x0,
            hi: x1,
        })
    } else {
        None
    }
}
fn minimum(a: f64, b: f64) -> f64 {
    if a == 0. && b == 0. {
        f64::from_bits(a.to_bits() | b.to_bits())
    } else {
        a.min(b)
    }
}
fn maximum(a: f64, b: f64) -> f64 {
    if a == 0. && b == 0. {
        f64::from_bits(a.to_bits() & b.to_bits())
    } else {
        a.max(b)
    }
}
fn push<T: Copy>(v: &mut Vec<T>, value: T, limit: usize, b: &mut Budget) -> Result<()> {
    b.reserve(v, v.len() + 1, limit)?;
    b.take(1)?;
    v.push(value);
    Ok(())
}
pub struct Conformed {
    pub prepared: Prepared,
    pub sides: Option<Vec<u8>>,
}
/// Completes source edge station insertion; height draping and all earlier
/// step/raster/cut stages must still use their actual source inputs and order.
pub fn conform(
    previous: Prepared,
    mut sides: Option<Vec<u8>>,
    box_: [f64; 4],
    spacing: f64,
    limits: Limits,
) -> Result<Conformed> {
    let hard = Limits::default();
    if limits.vertices > hard.vertices
        || limits.indices > hard.indices
        || limits.bytes > hard.bytes
        || limits.work > hard.work
        || previous.peak_bytes > limits.bytes
        || previous.work > limits.work
    {
        return Err(Error::Limit);
    }
    if !box_.iter().all(|v| v.is_finite() && v.abs() <= 1e6)
        || box_[0] >= box_[2]
        || box_[1] >= box_[3]
        || box_[2] - box_[0] > 4096.
        || box_[3] - box_[1] > 4096.
        || !spacing.is_finite()
        || !(0.125..=4096.).contains(&spacing)
    {
        return Err(Error::Invalid);
    }
    let mut g = previous.geometry;
    if g.positions.len() > limits.vertices || g.indices.len() > limits.indices {
        return Err(Error::Limit);
    }
    if !g.indices.len().is_multiple_of(3)
        || g.extra
            .as_ref()
            .is_some_and(|v| v.len() != g.positions.len())
        || sides.as_ref().is_some_and(|v| v.len() != g.positions.len())
    {
        return Err(Error::Invalid);
    }
    let mut b = Budget {
        cancel: None,
        limits,
        bytes: 0,
        peak: previous.peak_bytes,
        work: previous.work,
    };
    b.add(
        g.retained_bytes()
            + sides.as_ref().map_or(0, Vec::capacity)
            + size_of::<Conformed>()
            + size_of::<Cuts>()
            + size_of::<Budget>()
            + 3 * size_of::<Vec<usize>>(),
    )?;
    b.take(g.positions.len() + g.indices.len() + sides.as_ref().map_or(0, Vec::len))?;
    if !g
        .positions
        .iter()
        .flatten()
        .all(|v| v.is_finite() && v.abs() <= 1e6)
        || !g.indices.iter().all(|&v| v < g.positions.len())
    {
        return Err(Error::Invalid);
    }
    let mut cuts = Cuts {
        table: Vec::new(),
        len: 0,
    };
    let mut out = Vec::new();
    let mut ring = Vec::new();
    let mut stations = Vec::new();
    for k in (0..g.indices.len()).step_by(3) {
        b.take(1)?;
        let tri = [g.indices[k], g.indices[k + 1], g.indices[k + 2]];
        ring.clear();
        let mut changed = false;
        for j in 0..3 {
            let a = tri[j];
            let z = tri[(j + 1) % 3];
            push(&mut ring, a, limits.vertices, &mut b)?;
            let Some(e) = edge(g.positions[a], g.positions[z], box_) else {
                continue;
            };
            if (e.b - e.a).abs() <= EPS {
                continue;
            }
            let lo = maximum(e.lo, minimum(e.a, e.b));
            let hi = minimum(e.hi, maximum(e.a, e.b));
            if hi - lo <= EPS {
                continue;
            }
            stations.clear();
            if e.lo > minimum(e.a, e.b) + EPS && e.lo < maximum(e.a, e.b) - EPS {
                push(&mut stations, e.lo, limits.vertices, &mut b)?;
            }
            let mut u = ((lo / spacing).floor() + 1.) * spacing;
            while u < hi - EPS {
                push(&mut stations, u, limits.vertices, &mut b)?;
                let next = u + spacing;
                if next == u {
                    return Err(Error::Limit);
                }
                u = next;
            }
            if e.hi > minimum(e.a, e.b) + EPS && e.hi < maximum(e.a, e.b) - EPS {
                push(&mut stations, e.hi, limits.vertices, &mut b)?;
            }
            if e.b < e.a {
                b.take(stations.len())?;
                stations.reverse();
            }
            for &u in &stations {
                let key = Key {
                    a: a.min(z),
                    b: a.max(z),
                    u: if u == 0. { 0 } else { u.to_bits() },
                };
                let id = if let Some(id) = cuts.get(key, &mut b)? {
                    id
                } else {
                    let t = (u - e.a) / (e.b - e.a);
                    let id = g.positions.len();
                    push(
                        &mut g.positions,
                        [
                            if e.vertical { e.normal } else { u },
                            0.,
                            -(if e.vertical { u } else { e.normal }),
                        ],
                        limits.vertices,
                        &mut b,
                    )?;
                    if let Some(extra) = &mut g.extra {
                        let v = extra[a] + (extra[z] - extra[a]) * t;
                        push(extra, v, limits.vertices, &mut b)?;
                    }
                    if let Some(side) = &mut sides {
                        let v = side[a];
                        push(side, v, limits.vertices, &mut b)?;
                    }
                    cuts.insert(key, id, &mut b)?;
                    id
                };
                push(&mut ring, id, limits.vertices, &mut b)?;
                changed = true;
            }
        }
        if !changed {
            let needed = out.len() + 3;
            b.reserve(&mut out, needed, limits.indices)?;
            b.take(3)?;
            out.extend(tri);
            continue;
        }
        let centre = g.positions.len();
        let x = tri.iter().fold(0., |sum, &i| sum + g.positions[i][0]) / 3.;
        let z = tri.iter().fold(0., |sum, &i| sum + g.positions[i][2]) / 3.;
        push(&mut g.positions, [x, 0., z], limits.vertices, &mut b)?;
        if let Some(extra) = &mut g.extra {
            let v = tri.iter().fold(0., |sum, &i| sum + extra[i]) / 3.;
            push(extra, v, limits.vertices, &mut b)?;
        }
        if let Some(side) = &mut sides {
            let v = side[tri[0]];
            push(side, v, limits.vertices, &mut b)?;
        }
        for j in 0..ring.len() {
            b.take(1)?;
            let a = ring[j];
            let z = ring[(j + 1) % ring.len()];
            let area = (g.positions[a][0] - g.positions[centre][0])
                * (g.positions[z][2] - g.positions[centre][2])
                - (g.positions[a][2] - g.positions[centre][2])
                    * (g.positions[z][0] - g.positions[centre][0]);
            if area.abs() > EPS * EPS {
                let needed = out.len() + 3;
                b.reserve(&mut out, needed, limits.indices)?;
                b.take(3)?;
                out.extend([centre, a, z]);
            }
        }
    }
    g.indices = out;
    Ok(Conformed {
        prepared: Prepared {
            geometry: g,
            work: b.work,
            peak_bytes: b.peak,
            passes: previous.passes,
        },
        sides,
    })
}
