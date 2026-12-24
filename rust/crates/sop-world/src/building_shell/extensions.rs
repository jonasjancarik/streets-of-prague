//! The low blank walls of houses: extensions, lean-tos, garages under the same roof. The shell
//! has no windows for them, so they get what such a wall has: a garage door where a car can reach
//! it, a side door on its step, a small barred window or two, an air vent, a pipe and gutter or
//! a sheet metal edge on top (native_bins/street_props/yards.rs hangs them up).
use super::{
    frontage::meet,
    placement::{Wall, ground, hash, inside, lowest, mapped_wall, top_at},
    yards::{Front, HOUSES, Part, Ways, Yard},
    *,
};
type P2 = [f64; 2];

/// How low a wall may end over the ground, and how high.
const LOW: f64 = 1.5;
const HIGH: f64 = 5.2;
/// The wall is looked at in steps of this length.
const STEP: f64 = 0.25;
/// Work of its own, so that a tile with too much of it loses only these pieces.
const WORK: u64 = 12_000_000;

/// A stretch of a blank wall with open ground before it.
struct Run {
    wall: usize,
    from: f64,
    to: f64,
    /// Whether the stretch reaches the wall's own ends.
    ends: [bool; 2],
    level: f64,
    drop: f64,
    top: f64,
    even: bool,
    flat: bool,
    car: bool,
    house: usize,
    luck: f64,
}
/// Whether a point of the wall, `x` along it and `y` high, is on one of its triangles.
fn covers(a: &[[f32; 4]], w: &Wall, x: f64, y: f64) -> bool {
    under(a, w, x, y).next().is_some()
}
fn under<'a>(a: &'a [[f32; 4]], w: &'a Wall, x: f64, y: f64) -> impl Iterator<Item = usize> + 'a {
    w.tris.iter().copied().filter(move |&t| {
        let p: [[f64; 2]; 3] = std::array::from_fn(|i| [f64::from(a[t * 3 + i][0]), f64::from(a[t * 3 + i][1])]);
        let side = |a: P2, b: P2| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
        let s = [side(p[0], p[1]), side(p[1], p[2]), side(p[2], p[0])];
        s.iter().all(|v| *v >= -1e-3) || s.iter().all(|v| *v <= 1e-3)
    })
}
/// The free gaps between what already hangs on a stretch.
fn gaps(from: f64, to: f64, taken: &mut [[f64; 2]]) -> Vec<[f64; 2]> {
    taken.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut at = from;
    let mut out = Vec::new();
    for t in taken.iter() {
        out.push([at, t[0]]);
        at = at.max(t[1]);
    }
    out.push([at, to]);
    out.retain(|g| g[1] - g[0] > 0.05);
    out
}
/// `plain` are the walls of garages and sheds, `hidden` the triangles that something else
/// replaces, `owners` which triangles belong to one house.
#[allow(clippy::too_many_arguments)]
pub(super) fn prepare(world: &World, input: &Inputs, vertices: &[Vertex], attrs: &[[f32; 4]], walls: &[Wall], owners: &[usize], plain: &[usize], hidden: &[u32], codes: &[u8], doors: &[Front], spent: &mut u64) -> Result<Vec<Front>> {
    let mut work = 0u64;
    let room = WORK.min((crate::facade_route::MAX_WORK as u64).saturating_sub(*spent));
    let candidates = walls.iter().enumerate().filter(|(i, w)| {
        let t = w.tris[0];
        let blank = attrs[t * 3][3] >= super::placement::BARE || attrs[t * 3][3] < 5. && (w.rows.is_empty() || w.rows.contains(&0));
        blank && w.tris.iter().all(|t| attrs[t * 3][2] > 0. && crate::building_shell::drawn(attrs[t * 3][3])) && w.to - w.from > 0.7 && w.to - w.from < 80.
            && (LOW..HIGH + 1.5).contains(&(w.top_y - w.base))
            && !plain.contains(i)
            && w.tris.iter().all(|t| hidden.binary_search(&(*t as u32)).is_err())
            // Upright pieces of a roof become its covering later on.
            && w.tris.iter().all(|t| !(1..=10).contains(&(codes[*t] & 15)))
    }).map(|(i, _)| i).collect::<Vec<_>>();
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    // Corners of flat roofs, for the walls that carry one.
    let key = |v: &Vertex| v.position.map(|p| (p * 20.).round() as i64);
    let flat = vertices.as_chunks::<3>().0.iter().filter(|t| {
        let [p, q, r] = [t[0], t[1], t[2]].map(|v| glam::DVec3::from_array(v.position.map(f64::from)));
        let n = (q - p).cross(r - p);
        n.y.abs() > 0.995 * n.length() && n.length() > 1e-6
    }).flatten().map(key).collect::<std::collections::HashSet<_>>();
    // Houses the survey lacks are drawn from OpenStreetMap, some of them into those it has.
    let added = world.tiles[0].metadata.buildings.iter().filter(|b| b.no_ipr && !b.rings.is_empty()).map(|b| {
        let r = b.rings[0].iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |m, p| [m[0].min(p[0]), m[1].min(p[1]), m[2].max(p[0]), m[3].max(p[1])]);
        (r, &b.rings)
    }).collect::<Vec<_>>();
    let ways = Ways::new(world);
    let mut runs = Vec::<Run>::new();
    for &n in &candidates {
        let w = &walls[n];
        work += (walls.len() + input.shapes.len() + added.len()) as u64 + input.rays.len() as u64;
        if work > room {
            break;
        }
        if mapped_wall(vertices, w, input) {
            continue;
        }
        let along = [(w.b[0] - w.a[0]) / w.length, (w.b[1] - w.a[1]) / w.length];
        let at = |s: f64, out: f64| [w.a[0] + along[0] * (w.from + s) + w.nx * out, -(w.a[1] + along[1] * (w.from + s) + w.nz * out)];
        let length = w.to - w.from;
        let (p, q) = (at(0., 0.), at(length, 0.));
        let touches = |b: &[f64; 4], r: f64| (0..2).all(|i| p[i].min(q[i]) < b[i + 2] + r && p[i].max(q[i]) > b[i] - r);
        let near = input.shapes.iter().enumerate().filter(|(_, s)| !s.part && touches(&s.bounds, 9.)).collect::<Vec<_>>();
        let added = added.iter().filter(|(b, _)| touches(b, 2.5)).map(|(_, r)| *r).collect::<Vec<_>>();
        // Walls that stand close before this one, also those that no outline tells of.
        let foot = lowest(w, vertices);
        let close = walls.iter().enumerate().filter(|(i, o)| {
            let b = [o.a[0].min(o.b[0]), -o.a[1].max(o.b[1]), o.a[0].max(o.b[0]), -o.a[1].min(o.b[1])];
            *i != n && touches(&b, 2.) && o.top_y > foot + 0.3
        }).filter(|(_, o)| lowest(o, vertices) < foot + 2.4).map(|(_, o)| ([[o.a[0], -o.a[1]], [o.b[0], -o.b[1]]], o.nx * w.nx + o.nz * w.nz)).collect::<Vec<_>>();
        // The survey cuts tall fronts into strips: with more of the front on top, this is no low wall.
        let upper = walls.iter().enumerate().filter(|(i, o)| {
            *i != n && o.nx * w.nx + o.nz * w.nz > 0.95 && o.top_y > w.top_y + 0.8 && lowest(o, vertices) < w.top_y + 0.6
                && ((o.a[0] - w.a[0]) * w.nx + (o.a[1] - w.a[1]) * w.nz).abs() < 0.35
        }).map(|(_, o)| {
            let along = |p: P2| (p[0] - w.a[0]) * along[0] + (p[1] - w.a[1]) * along[1] - w.from;
            (along(o.a).min(along(o.b)), along(o.a).max(along(o.b)))
        }).collect::<Vec<_>>();
        let steps = (length / STEP).ceil().clamp(1., 400.) as usize;
        let cell = |k: usize| (k as f64 + 0.5) / steps as f64 * length;
        work += steps as u64 * (near.iter().map(|(_, s)| 5 * s.rings.iter().map(Vec::len).sum::<usize>() as u64).sum::<u64>() + added.iter().map(|r| 5 * r.iter().map(Vec::len).sum::<usize>() as u64).sum::<u64>() + close.len() as u64 + 6 * w.tris.len() as u64);
        if work > room {
            break;
        }
        let blank = attrs[w.tris[0] * 3][3] >= 5. || w.rows.is_empty();
        let mut free = Vec::with_capacity(steps);
        for k in 0..steps {
            let s = cell(k);
            let [x, y] = at(s, 0.35);
            let level = ground(world, x, y)?;
            let top = top_at(attrs, w, s) + w.base;
            let bay = if blank { 0 } else { w.rows[((s / w.bay) as usize).min(w.rows.len() - 1)] };
            let stands = bay == 0 && (LOW..HIGH).contains(&(top - level)) && covers(attrs, w, s, level + 0.3 - w.base) && covers(attrs, w, s, top - 0.15 - w.base);
            let open = stands && !upper.iter().any(|(from, to)| (*from..*to).contains(&s)) && {
                let own = near.iter().filter(|(_, s1)| inside(at(s, -0.8), &s1.rings)).map(|(i, _)| *i).collect::<Vec<_>>();
                !near.iter().any(|(i, s1)| {
                    let mine = own.contains(i);
                    [0.3, 0.9, 1.4, 2.].iter().any(|d| (!mine || *d == 1.4) && inside(at(s, *d), &s1.rings))
                }) && !added.iter().any(|r| [0.1, 0.5, 0.9, 1.4, 2.].iter().any(|d| inside(at(s, *d), r))) && !close.iter().any(|(o, facing)| {
                    let (from, to) = (if *facing < -0.9 { -0.36 } else { 0.08 }, 1.7);
                    meet(at(s, from), at(s, to), o[0], o[1]).is_some()
                })
            };
            free.push(open.then_some((level, top)));
        }
        let mut k = 0;
        while k < steps {
            let end = (k..steps).find(|&e| free[e].is_none()).unwrap_or(steps);
            let cells = free[k..end].iter().flatten().copied().collect::<Vec<_>>();
            let (first, last) = (k, end);
            k = end + 1;
            if cells.is_empty() {
                continue;
            }
            let range = |f: fn(&(f64, f64)) -> f64| cells.iter().map(f).fold((f64::INFINITY, f64::NEG_INFINITY), |m, v| (m.0.min(v), m.1.max(v)));
            let ((dip, level), (top, crest)) = (range(|c| c.0), range(|c| c.1));
            let (from, to) = (first as f64 / steps as f64 * length, last as f64 / steps as f64 * length);
            if to - from < 0.7 {
                continue;
            }
            let t = w.tris[0];
            let house = if owners[t] == usize::MAX { t } else { owners[t] };
            let edge = w.tris.iter().flat_map(|t| &vertices[t * 3..t * 3 + 3]).filter(|v| f64::from(v.position[1]) > top - 0.06).map(key).collect::<std::collections::HashSet<_>>();
            let middle = (from + to) / 2.;
            // What stands in the way of a car, other than the house itself.
            let shut = |a: P2, b: P2| near.iter().any(|(_, s)| !inside(at(middle, -0.8), &s.rings) && s.rings.iter().any(|r| (0..r.len()).any(|i| meet(a, b, r[i], r[(i + 1) % r.len()]).is_some())));
            let (hit, tarmac) = ways.reach(|out| at(middle, out), shut, &mut work);
            let [x, y] = at(middle, 2.6);
            let car = (hit.is_some_and(|m| m < 11.) || tarmac >= 1.8) && (ground(world, x, y)? - level).abs() < 0.5
                && !near.iter().any(|(_, s)| [2.8, 4.2].iter().any(|d| inside(at(middle, *d), &s.rings)));
            runs.push(Run {
                wall: n, from, to, ends: [first == 0, last == steps], level, drop: level - dip, top, even: crest - top < 0.07,
                flat: edge.iter().filter(|k| flat.contains(*k)).count() >= 2, car, house, luck: hash(at(middle, 0.)[0], at(middle, 0.)[1]),
            });
        }
    }
    // The larger stretches choose first: each extension has one garage, one side door and
    // drains to one side.
    let near = |a: &Run, b: &Run| a.house == b.house && {
        let (p, q) = (&walls[a.wall], &walls[b.wall]);
        ((p.a[0] + p.b[0] - q.a[0] - q.b[0]) / 2.).hypot((p.a[1] + p.b[1] - q.a[1] - q.b[1]) / 2.) < 14.
    };
    runs.sort_by(|a, b| b.car.cmp(&a.car).then((b.to - b.from).total_cmp(&(a.to - a.from))).then(a.wall.cmp(&b.wall)).then(a.from.total_cmp(&b.from)));
    let mut out = Vec::<Front>::new();
    let mut had = Vec::<(usize, Part)>::new();
    for (i, r) in runs.iter().enumerate() {
        let w = &walls[r.wall];
        let along = [(w.b[0] - w.a[0]) / w.length, (w.b[1] - w.a[1]) / w.length];
        let paint = (hash(vertices[r.house * 3].position[0].into(), vertices[r.house * 3].position[2].into()) * 4096.) as u16;
        let luck = |salt: f64| hash(r.luck * 91.7 + salt, salt * 3.1);
        let has = |had: &[(usize, Part)], part: Part| had.iter().any(|(k, p)| *p == part && near(&runs[*k], r));
        let mut add = |part: Part, s: f64, width: f64, level: f64, top: f64| {
            // All of the piece lies on the wall, and nothing hangs there yet.
            let hung = !matches!(part, Part::Edge | Part::Gutter);
            // Some walls bend a little on their way; there it would stand off the plaster.
            let lies = |x: f64, y: f64| {
                let p = [w.a[0] + along[0] * (w.from + x), w.a[1] + along[1] * (w.from + x)];
                under(attrs, w, x, y).any(|t| {
                    let v = [0, 1, 2].map(|i| glam::DVec3::from_array(vertices[t * 3 + i].position.map(f64::from)));
                    let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize_or_zero();
                    n.x * w.nx + n.z * w.nz > 0.992 && (glam::DVec3::new(p[0], w.base + y, p[1]) - v[0]).dot(n).abs() < 0.02
                })
            };
            let whole = [-0.5, 0., 0.5].iter().all(|k| {
                let x = (s + k * width).clamp(0.01, w.to - w.from - 0.01);
                [0.02, 0.5, 0.98].iter().filter(|f| hung || **f == 0.02).all(|f| lies(x, (level + (top - level) * f).max(r.level + 0.03) - w.base))
            });
            let at = [w.a[0] + along[0] * (w.from + s), -(w.a[1] + along[1] * (w.from + s))];
            let normal = [w.nx, -w.nz];
            let taken = out.iter().chain(doors).any(|o| {
                let [dx, dy] = [o.at[0] - at[0], o.at[1] - at[1]];
                let side = (dx * normal[1] - dy * normal[0]).abs();
                normal[0] * o.normal[0] + normal[1] * o.normal[1] > 0.7 && (dx * normal[0] + dy * normal[1]).abs() < 0.7
                    && side < (width + o.width) / 2. - 0.01 && level < o.top && top > o.level
            });
            // Nothing stands before it at its own height.
            work += walls.len() as u64;
            let shut = hung && whole && !taken && walls.iter().enumerate().any(|(i, o)| {
                let out = |k: f64, d: f64| [w.a[0] + along[0] * (w.from + s + k * width) + w.nx * d, w.a[1] + along[1] * (w.from + s + k * width) + w.nz * d];
                i != r.wall && o.top_y > level + 0.1 && [-0.5, 0., 0.5].iter().any(|k| meet(out(*k, 0.05), out(*k, 1.3), o.a, o.b).is_some()) && lowest(o, vertices) < top
            });
            let fits = whole && !taken && !shut && work < room && out.len() < HOUSES;
            if fits {
                out.push(Front { kind: Yard::House(part), at, normal, width, level, top, flat: r.flat, lane: r.car, paint, parent: w.tris[0] as u32 });
            }
            fits
        };
        let high = r.top - r.level;
        // Its top: a gutter and a pipe on one side, a folded sheet on the others.
        let level_top = r.even && (r.to - r.from) > 1.2;
        let mut taken = Vec::<[f64; 2]>::new();
        // How much of the wall's top the gutter or the sheet covers.
        let mut eaves = 0.1;
        if level_top {
            let [a, b] = [if r.ends[0] { r.from - 0.04 } else { r.from }, if r.ends[1] { r.to + 0.04 } else { r.to }];
            let gutter = r.to - r.from > 2. && !has(&had, Part::Gutter);
            if gutter || r.flat {
                let part = if gutter { Part::Gutter } else { Part::Edge };
                if add(part, (a + b) / 2., b - a, r.top - if gutter { 0.2 } else { 0.08 }, r.top) {
                    had.push((i, part));
                    eaves = if gutter { 0.22 } else { 0.1 };
                }
            }
            if gutter && high > 2. {
                let right = if r.ends[0] == r.ends[1] { luck(1.) < 0.5 } else { r.ends[1] };
                let s = if right { r.to - 0.16 } else { r.from + 0.16 };
                if add(Part::Pipe, s, 0.12, r.level, r.top - 0.2) {
                    taken.push([s - 0.14, s + 0.14]);
                }
            }
        }
        // Some of the short ones stay bare.
        if luck(2.) < 0.25 && r.to - r.from < 4. {
            continue;
        }
        let mut free = gaps(r.from + 0.18, r.to - 0.18, &mut taken);
        let widest = |free: &[[f64; 2]]| free.iter().copied().max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0]))).unwrap_or([0.; 2]);
        let gap = widest(&free);
        if r.car && high >= 2.2 && r.drop < 0.2 && gap[1] - gap[0] >= 2.45 && !has(&had, Part::Garage) && luck(3.) < 0.8 {
            let long = gap[1] - gap[0];
            let tall = (high - 0.22).clamp(1.9, 2.3);
            let twice = long > 5.9 && luck(4.) < 0.5;
            let wide = if twice { 2.7 } else { (long - 0.1).min(2.75) };
            let side = if long < 4.4 { (gap[0] + gap[1]) / 2. } else if luck(5.) < 0.5 { gap[0] + wide / 2. + 0.15 } else { gap[1] - wide / 2. - 0.15 };
            let away = if side < (gap[0] + gap[1]) / 2. { wide + 0.35 } else { -wide - 0.35 };
            for s in [Some(side), twice.then_some(side + away)].into_iter().flatten() {
                if add(Part::Garage, s, wide, r.level, r.level + tall) {
                    taken.push([s - wide / 2. - 0.12, s + wide / 2. + 0.12]);
                    had.push((i, Part::Garage));
                }
            }
            free = gaps(r.from + 0.18, r.to - 0.18, &mut taken);
        }
        let gap = widest(&free);
        if high >= 2.03 + eaves && r.drop < 0.35 && gap[1] - gap[0] >= 1.15 && !has(&had, Part::Door) && luck(6.) < 0.7 {
            // The step lifts it over the ground, as far as the wall is high enough.
            let step = (high - 2.01 - eaves).clamp(0.02, 0.15);
            let long = gap[1] - gap[0];
            let s = if long < 2. { (gap[0] + gap[1]) / 2. } else if luck(7.) < 0.5 { gap[0] + 0.62 } else { gap[1] - 0.62 };
            if add(Part::Door, s, 1.02, r.level + step, r.level + step + 2.01) {
                taken.push([s - 0.6, s + 0.6]);
                had.push((i, Part::Door));
            }
            free = gaps(r.from + 0.18, r.to - 0.18, &mut taken);
        }
        let sill = (high - 0.76 - eaves).min(1.42);
        for (k, g) in free.iter().enumerate() {
            let long = g[1] - g[0];
            let salt = 10. + k as f64 * 5.;
            if long >= 1.3 && sill > 1. && (long > 4. || luck(salt) < 0.82) {
                let n = if long > 7.5 { 3. } else if long > 3.4 { 2. } else { 1. };
                for j in 0..n as usize {
                    add(Part::Window, g[0] + long * (j as f64 + 0.5) / n, 1.08, r.level + sill, r.level + sill + 0.67);
                }
            } else if long >= 0.6 && luck(salt + 1.) < 0.45 {
                let up = if luck(salt + 2.) < 0.5 { 0.32 } else { (high - 0.62).min(2.1) };
                add(Part::Vent, g[0] + long * 0.5, 0.46, r.level + up, r.level + up + 0.29);
            }
        }
    }
    charge(spent, work.min(room))?;
    Ok(out)
}
/// Takes away what would hang on triangles that aren't drawn: another model stands in their place.
pub(super) fn keep_on_walls(fronts: &mut Vec<Front>, faces: &[Vertex], parents: &[u32], gone: impl Fn(u32) -> bool) {
    if !fronts.iter().any(|f| matches!(f.kind, Yard::House(_))) {
        return;
    }
    let v = |v: &Vertex| glam::DVec3::from_array(v.position.map(f64::from));
    let missing = faces.as_chunks::<3>().0.iter().zip(parents).filter(|(_, p)| gone(**p)).map(|(t, _)| [v(&t[0]), v(&t[1]), v(&t[2])]).collect::<Vec<_>>();
    fronts.retain(|f| {
        let p = glam::DVec3::new(f.at[0], (f.level + f.top) / 2., -f.at[1]);
        !matches!(f.kind, Yard::House(_)) || !missing.iter().any(|t| {
            let near = (0..3).all(|k| t.iter().any(|v| v[k] > p[k] - 0.1) && t.iter().any(|v| v[k] < p[k] + 0.1));
            let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            near && n.y.abs() < 0.3 && (p - t[0]).dot(n).abs() < 0.1
                && (0..3).all(|i| (t[(i + 1) % 3] - t[i]).cross(p - t[i]).dot(n) > -0.02 * t[(i + 1) % 3].distance(t[i]))
        })
    });
}
#[test]
fn gaps_lie_between_what_hangs_on_a_wall() {
    assert_eq!(gaps(0., 4., &mut []), [[0., 4.]]);
    assert_eq!(gaps(0., 6., &mut [[4., 5.], [0., 1.]]), [[1., 4.], [5., 6.]]);
    assert!(gaps(0., 1., &mut [[-1., 2.]]).is_empty());
}
