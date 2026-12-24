//! The roofs over petrol stations. The map draws them as blocks down to the ground, like any
//! building. Those that stand clear of a shop (assets/street-props/fuel_stations.py) become a
//! slab in the air here, for the eye, for collisions and for the grid of what can be walked;
//! what holds them up and stands below is native_bins/street_props/fuel.rs. Seen from above
//! they keep their outline and height.
use crate::{MapIndex, TileMetadata, bounded::{in_polygon, in_ring}};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::OnceLock,
};
type P2 = [f64; 2];

/// From the edge of the roof down to the panels under it, metres.
pub(crate) const SLAB: f64 = 0.9;
/// How far the surveyed corners may lie from the outline.
const LOOSE: f64 = 0.35;

#[derive(serde::Deserialize)]
pub(crate) struct Station {
    /// Ten-millionths of a degree, longitude first, here and in the outlines.
    pub at: P2,
    pub lpg: bool,
    pub lorries: bool,
    pub canopies: Vec<Roof>,
}
#[derive(serde::Deserialize)]
pub(crate) struct Roof {
    way: String,
    top: Option<f64>,
    ring: Vec<P2>,
}
/// One canopy in the city's metres.
#[derive(Clone, Debug)]
pub struct Canopy {
    /// Counterclockwise, not closed.
    pub(crate) ring: Vec<P2>,
    /// The height of the roof's edge, where it is surveyed.
    pub(crate) top: Option<f64>,
    pub(crate) way: &'static str,
    /// Its place in `stations`.
    pub(crate) station: usize,
}
pub(crate) fn stations() -> &'static [Station] {
    static ALL: OnceLock<Vec<Station>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_slice(include_bytes!("../../../assets/fuel-stations-v1.json")).expect("the petrol stations are part of the program"))
}
/// Whether this building of the map is an opened canopy.
pub(crate) fn opened(id: &str) -> bool {
    static WAYS: OnceLock<HashSet<&'static str>> = OnceLock::new();
    WAYS.get_or_init(|| stations().iter().flat_map(|s| &s.canopies).map(|c| c.way.as_str()).collect()).contains(id)
}
fn away(ring: &[P2], p: P2) -> f64 {
    ring.iter().zip(ring.iter().cycle().skip(1)).fold(f64::INFINITY, |d, (a, b)| {
        let v = [b[0] - a[0], b[1] - a[1]];
        let l = (v[0] * v[0] + v[1] * v[1]).max(1e-9);
        let t = (((p[0] - a[0]) * v[0] + (p[1] - a[1]) * v[1]) / l).clamp(0., 1.);
        d.min((p[0] - a[0] - t * v[0]).hypot(p[1] - a[1] - t * v[1]))
    })
}
impl Canopy {
    pub(crate) fn holds(&self, p: P2) -> bool {
        in_ring(&self.ring, p[0], p[1])
    }
    /// Metres to its edge.
    pub(crate) fn edge(&self, p: P2) -> f64 {
        away(&self.ring, p)
    }
    /// A tile knows only its own ground. Where a roof reaches past the tile, this corner
    /// alone says how high the ground is under it.
    pub(crate) fn foot(&self, [x0, y0, x1, y1]: [f64; 4]) -> Option<P2> {
        let own = |p: &&P2| p[0] >= x0 && p[1] >= y0 && p[0] <= x1 && p[1] <= y1;
        if self.ring.iter().all(|p| own(&p)) {
            return None;
        }
        let far = |p: &P2| (p[0] - (x0 + x1) / 2.).hypot(p[1] - (y0 + y1) / 2.);
        self.ring.iter().filter(own).min_by(|a, b| far(a).total_cmp(&far(b))).copied()
    }
    fn covers(&self, p: P2, loose: f64) -> bool {
        self.holds(p) || self.edge(p) < loose
    }
}
/// The canopies that reach a tile of these bounds.
fn on(index: &MapIndex, [x0, y0, x1, y1]: [f64; 4]) -> Vec<Canopy> {
    let mut out = Vec::new();
    let Ok(projection) = index.projection() else { return out };
    let local = |p: P2| projection.to_local(p[0] / 1e7, p[1] / 1e7);
    for (station, s) in stations().iter().enumerate() {
        let Ok(at) = local(s.at) else { continue };
        if at[0] < x0 - 200. || at[1] < y0 - 200. || at[0] > x1 + 200. || at[1] > y1 + 200. {
            continue;
        }
        for c in &s.canopies {
            let Ok(ring) = c.ring.iter().map(|p| local(*p)).collect::<Result<Vec<_>, _>>() else { continue };
            let low = ring.iter().fold([f64::INFINITY; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
            let high = ring.iter().fold([f64::NEG_INFINITY; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
            if low[0] < x1 && low[1] < y1 && high[0] > x0 && high[1] > y0 {
                out.push(Canopy { ring, top: c.top, way: &c.way, station });
            }
        }
    }
    out
}
/// Marks a tile's canopies as roofs in the air, before anything asks what stands on its ground.
pub(crate) fn mark(tile: &mut TileMetadata, index: &MapIndex) {
    if !tile.buildings.iter().any(|b| opened(&b.id)) {
        return;
    }
    tile.canopies = on(index, tile.r#box);
    // The yard is paved. The map often knows only the lanes, and grass would grow by the pumps.
    let yards = tile.canopies.iter().map(|c| within(&c.ring, tile.r#box)).filter(|r| r.len() > 2).map(|mut r| {
        // Clockwise and open, as the map's own outlines run.
        r.reverse();
        vec![r]
    }).collect::<Vec<_>>();
    tile.areas.entry("square_asphalt".into()).or_default().extend(yards);
    for b in tile.buildings.iter_mut().filter(|b| b.minh == 0. && opened(&b.id)) {
        b.minh = (b.h.unwrap_or(4.5) - SLAB).max(3.);
        b.canopy_base = tile.canopies.iter().find(|c| c.way == b.id).and_then(|c| c.foot(tile.r#box));
    }
}
/// The part of a ring inside a tile.
fn within(ring: &[P2], [x0, y0, x1, y1]: [f64; 4]) -> Vec<P2> {
    let mut out = ring.to_vec();
    for (k, limit, sign) in [(0, x0, 1.), (0, x1, -1.), (1, y0, 1.), (1, y1, -1.)] {
        let from = std::mem::take(&mut out);
        for (a, b) in from.iter().zip(from.iter().cycle().skip(1)) {
            let (p, q) = ((a[k] - limit) * sign, (b[k] - limit) * sign);
            if p >= 0. {
                out.push(*a);
            }
            if (p < 0.) != (q < 0.) {
                let t = p / (p - q);
                let mut c = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                c[k] = limit;
                out.push(c);
            }
        }
    }
    out
}
/// Raises the lower part of the surveyed blocks to the underside of the slab. The triangles
/// keep their number and order. Returns those of the canopies.
pub(crate) fn raise(bytes: &mut [u8], corner: P2, canopies: &[Canopy], kept: &[u32]) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    let count = bytes.get(..4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if bytes.len() < 8 + count * 18 {
        return out;
    }
    let word = |b: &[u8], at: usize| i16::from_le_bytes([b[at], b[at + 1]]);
    for c in canopies {
        let Some(top) = c.top else { continue };
        let soffit = top - SLAB;
        let low = c.ring.iter().fold([f64::INFINITY; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
        let high = c.ring.iter().fold([f64::NEG_INFINITY; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
        // Bodies hang together by their corners. One that also has a corner elsewhere is a
        // neighbour that only touches the canopy.
        let mut near = Vec::new();
        for t in 0..count {
            let v: [[i16; 3]; 3] = std::array::from_fn(|v| std::array::from_fn(|k| word(bytes, 8 + t * 18 + v * 6 + k * 2)));
            let on = v.map(|p| [corner[0] + f64::from(p[0]) / 100., corner[1] + f64::from(p[2]) / 100.]);
            if on.iter().any(|p| (0..2).all(|k| p[k] > low[k] - LOOSE && p[k] < high[k] + LOOSE)) {
                near.push((t, v, on.iter().all(|p| c.covers(*p, LOOSE))));
            }
        }
        let mut up = (0..near.len()).collect::<Vec<_>>();
        fn root(up: &mut [usize], mut i: usize) -> usize {
            while up[i] != i {
                up[i] = up[up[i]];
                i = up[i];
            }
            i
        }
        let mut corners = HashMap::new();
        for (i, (_, v, _)) in near.iter().enumerate() {
            for p in v {
                let other = *corners.entry(*p).or_insert(i);
                let (a, b) = (root(&mut up, i), root(&mut up, other));
                up[a] = b;
            }
        }
        let mut bodies = HashMap::<usize, (bool, i16, i16, Vec<usize>)>::new();
        for (i, (t, v, inside)) in near.iter().enumerate() {
            let body = bodies.entry(root(&mut up, i)).or_insert((true, i16::MAX, i16::MIN, Vec::new()));
            body.0 &= *inside && kept.binary_search(&(*t as u32)).is_err();
            for p in v {
                body.1 = body.1.min(p[1]);
                body.2 = body.2.max(p[1]);
            }
            body.3.push(*t);
        }
        for (whole, foot, head, triangles) in bodies.into_values() {
            // A kiosk below stays as it is, and so does what is mounted on the roof.
            if !whole || f64::from(foot) / 100. > soffit - 1. || f64::from(head) / 100. < top - 0.6 {
                continue;
            }
            let level = (soffit * 100.).round() as i16;
            for t in triangles {
                for v in 0..3 {
                    let at = 8 + t * 18 + v * 6 + 2;
                    if word(bytes, at) < level {
                        bytes[at..at + 2].copy_from_slice(&level.to_le_bytes());
                    }
                }
                out.insert(t as u32);
            }
        }
    }
    out
}
/// Empties the cells below the canopies, except where a kiosk stands.
pub(crate) fn clear(tile: &TileMetadata, geo: crate::raster::Geo, cells: &mut [u8]) {
    let [width, height] = geo.dimensions();
    let [x0, south] = [-geo.origin[0], geo.south_edge(height)];
    for c in &tile.canopies {
        let kiosks = tile.buildings.iter().filter(|b| b.minh < 3. && !b.part && b.rings.first().is_some_and(|r| r.iter().any(|p| c.covers(*p, 0.)))).collect::<Vec<_>>();
        let range = |k: usize, from: f64, n: usize| {
            let lo = c.ring.iter().fold(f64::INFINITY, |m, p| m.min(p[k]));
            let hi = c.ring.iter().fold(f64::NEG_INFINITY, |m, p| m.max(p[k]));
            (((lo - from) * 2.).floor().max(0.) as usize).min(n)..(((hi - from) * 2.).ceil().max(0.) as usize).min(n)
        };
        for row in range(1, south, height) {
            for column in range(0, x0, width) {
                let p = [x0 + (column as f64 + 0.5) / 2., south + (row as f64 + 0.5) / 2.];
                if c.holds(p) && !kiosks.iter().any(|b| in_polygon(&b.rings, p[0], p[1])) {
                    cells[row * width + column] = 0;
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const CORNER: P2 = [7000., -5250.];
    /// Four walls and a roof as the survey has them, a metre from the tile's corner upwards.
    fn body(out: &mut Vec<[[f64; 3]; 3]>, [x0, y0, x1, y1]: [f64; 4], foot: f64, head: f64) {
        let ring = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let at = |p: P2, z: f64| [p[0], z, p[1]];
        for i in 0..4 {
            let (a, b) = (ring[i], ring[(i + 1) % 4]);
            out.push([at(a, foot), at(b, foot), at(b, head)]);
            out.push([at(a, foot), at(b, head), at(a, head)]);
        }
        out.push([at(ring[0], head), at(ring[1], head), at(ring[2], head)]);
        out.push([at(ring[0], head), at(ring[2], head), at(ring[3], head)]);
    }
    fn packed(triangles: &[[[f64; 3]; 3]]) -> Vec<u8> {
        let mut out = (triangles.len() as u32).to_le_bytes().to_vec();
        out.extend([0; 4]);
        out.extend(triangles.iter().flatten().flatten().flat_map(|v| ((v * 100.).round() as i16).to_le_bytes()));
        out
    }
    fn canopy(top: Option<f64>) -> Canopy {
        let ring = [[10., 10.], [30., 10.], [30., 19.], [10., 19.]].map(|p| [CORNER[0] + p[0], CORNER[1] + p[1]]).to_vec();
        Canopy { ring, top, way: "way/1", station: 0 }
    }
    #[test]
    fn a_canopy_leaves_the_ground_and_its_kiosk_and_neighbour_stay() {
        let mut t = Vec::new();
        body(&mut t, [10., 10., 30., 19.], 212., 217.4);
        body(&mut t, [14., 12., 18., 15.], 212., 215.);
        body(&mut t, [30.05, 10., 40., 19.], 212., 216.);
        let before = packed(&t);
        let mut bytes = before.clone();
        let raised = raise(&mut bytes, CORNER, &[canopy(Some(217.4))], &[]);
        assert_eq!(raised, (0..10).collect());
        // The outline and the roof are as they were, the foot is under the roof's edge.
        let heights = |b: &[u8], t: usize| -> [i16; 3] { std::array::from_fn(|v| i16::from_le_bytes([b[8 + t * 18 + v * 6 + 2], b[8 + t * 18 + v * 6 + 3]])) };
        assert!((0..10).all(|t| heights(&bytes, t).iter().all(|h| [21650, 21740].contains(&(i32::from(*h))))));
        assert_eq!(bytes[8 + 180..], before[8 + 180..]);
        for (a, b) in bytes[8..188].chunks_exact(6).zip(before[8..188].chunks_exact(6)) {
            assert_eq!((&a[..2], &a[4..]), (&b[..2], &b[4..]));
        }
        // Nor one that a landmark keeps, or that is drawn from OpenStreetMap.
        let mut bytes = before.clone();
        assert!(raise(&mut bytes, CORNER, &[canopy(Some(217.4))], &[3]).is_empty() && raise(&mut bytes, CORNER, &[canopy(None)], &[]).is_empty());
        assert_eq!(bytes, before);
    }
    #[test]
    fn a_yard_ends_with_its_tile() {
        let ring = [[-5., 2.], [6., 2.], [6., 8.], [-5., 8.]];
        assert_eq!(within(&ring, [0., 0., 10., 10.]), [[0., 2.], [6., 2.], [6., 8.], [0., 8.]]);
        assert_eq!(within(&ring, [-10., 0., 10., 10.]), ring);
        assert!(within(&ring, [20., 0., 30., 10.]).is_empty());
    }
    #[test]
    fn every_station_lies_in_prague_and_opens_its_roofs() {
        assert!(stations().len() > 100 && stations().iter().map(|s| s.canopies.len()).sum::<usize>() > 140);
        for s in stations() {
            assert!((14.2e7..14.8e7).contains(&s.at[0]) && (49.9e7..50.2e7).contains(&s.at[1]));
            assert!(s.canopies.iter().all(|c| c.ring.len() > 2 && opened(&c.way)));
        }
        assert!(!opened("way/1"));
    }
}
