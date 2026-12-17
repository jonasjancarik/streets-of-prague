//! Source map/footing.ts. Horizontal caps include the inside of road islands.
use super::{Bins, Error, Polygon, Result, SoundTile, box_of, distance, on_polygon, spend};
type Point = [f64; 2];
const WIDTH: f64 = 0.3;

#[derive(Default)]
pub(super) struct Caps {
    edges: Vec<[Point; 2]>,
    bins: Bins,
}
impl Caps {
    pub(super) fn prepare(tile: &SoundTile) -> Result<Self> {
        let groups = [
            tile.roads.get("road"),
            tile.roads.get("sett"),
            tile.roads.get("trambed"),
            tile.areas.get("parking"),
        ];
        let mut out = Self::default();
        let rings = groups.into_iter().flatten().flatten().flatten();
        out.edges
            .try_reserve_exact(rings.clone().map(Vec::len).sum())
            .map_err(|_| Error::Limit)?;
        for ring in rings {
            for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                let [x, y, u, v] = box_of([a, b].into_iter());
                out.bins.add(
                    [x - WIDTH, y - WIDTH, u + WIDTH, v + WIDTH],
                    out.edges.len(),
                )?;
                out.edges.push([a, b]);
            }
        }
        Ok(out)
    }
    pub(super) fn covers(&self, x: f64, y: f64, work: &mut usize) -> Result<bool> {
        for &i in self.bins.at(x, y) {
            spend(work, 1)?;
            let [[a, b], [u, v]] = self.edges[i];
            if x < a.min(u) - WIDTH || x > a.max(u) + WIDTH {
                continue;
            }
            let dx = u - a;
            let dy = v - b;
            let den = dx * dx + dy * dy;
            let t =
                (((x - a) * dx + (y - b) * dy) / if den == 0. { 1. } else { den }).clamp(0., 1.);
            if distance(x - a - dx * t, y - b - dy * t) <= WIDTH {
                return Ok(true);
            }
        }
        Ok(false)
    }
    pub(super) fn bytes(&self) -> usize {
        self.bins.retained_bytes() + self.edges.capacity() * size_of::<[Point; 2]>()
    }
}

// Borrow the exact road rings. Rasterised tyre cover is too coarse for
// the two samples at 10 and 115 centimetres from a wall.
pub(super) fn frontage(tile: &SoundTile, budget: usize) -> Result<(Vec<Polygon>, usize)> {
    let mut strips = Vec::new();
    if tile.solid.is_empty() {
        return Ok((strips, 0));
    }
    let streets = [tile.roads.get("road"), tile.roads.get("sett")];
    let mut bins = Bins::default();
    let mut roads = Vec::new();
    for p in streets.into_iter().flatten().flatten() {
        let bounds = box_of(p[0].iter().copied());
        bins.add(bounds, roads.len())?;
        roads.push((p, bounds));
    }
    if roads.is_empty() {
        return Ok((strips, 0));
    }
    let index_bytes = bins.retained_bytes() + roads.capacity() * size_of::<(&Polygon, [f64; 4])>();
    if index_bytes > budget {
        return Err(Error::Limit);
    }
    let street = |[x, y]: Point| -> Result<bool> {
        let mut work = 0;
        for &i in bins.at(x, y) {
            let (p, [a, b, u, v]) = roads[i];
            if x >= a && x <= u && y >= b && y <= v && on_polygon(x, y, p, &mut work)? {
                return Ok(true);
            }
        }
        Ok(false)
    };
    let [west, south, east, north] = tile.r#box;
    let mut probes = 0usize;
    for polygon in &tile.solid {
        let ring = &polygon[0];
        let edges = ring.iter().zip(ring.iter().cycle().skip(1));
        let area = edges
            .clone()
            .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
            .sum::<f64>();
        let sign = if area == 0. { 0. } else { area.signum() };
        for (&[x, y], &[u, v]) in edges {
            let len = (u - x).hypot(v - y);
            if len < 3. {
                continue;
            }
            let nx = sign * (v - y) / len;
            let ny = sign * (x - u) / len;
            let point = |s: f64, d: f64| [x + (u - x) * s + nx * d, y + (v - y) * s + ny * d];
            let steps = (len / 2.).ceil() as usize;
            let mut clear = false;
            for j in 0..steps {
                probes += 1;
                if probes > super::MAX_POINTS {
                    return Err(Error::Limit);
                }
                let s = (j as f64 + 0.5) / steps as f64;
                let [a, b] = point(s, 1.15);
                if a <= west || a >= east || b <= south || b >= north || !street([a, b])? {
                    clear = false;
                    break;
                }
                if !street(point(s, 0.1))? {
                    clear = true;
                }
            }
            if clear {
                if (strips.len() + 1) * 160 > budget - index_bytes {
                    return Err(Error::Limit);
                }
                strips.push(vec![vec![
                    point(0., -0.65),
                    point(1., -0.65),
                    point(1., 1.15),
                    point(0., 1.15),
                ]]);
            }
        }
    }
    Ok((strips, index_bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound_surface::{EffectiveSource, Footing, Override, PreparedTile};
    #[test]
    fn wall_strip_requires_continuous_street_and_caps_follow_island_holes() {
        let mut tile: SoundTile = serde_json::from_str(
            r#"{
 "box":[0,0,32,32],"buildings":[],
 "areas":{"park":[[[[0,0],[32,0],[32,32],[0,32]]]]},
 "roads":{"road":[[[[8,4],[22,4],[22,24],[8,24]],[[12,10],[16,10],[16,14],[12,14]]]]}
 }"#,
        )
        .unwrap();
        tile.solid = vec![vec![vec![[2., 6.], [7., 6.], [7., 13.], [2., 13.]]]];
        let (strips, _) = frontage(&tile, 65536).unwrap();
        assert_eq!(strips.len(), 1);
        tile.areas.insert("square".into(), strips);
        let p = PreparedTile::prepare(
            tile,
            EffectiveSource {
                bridge_preview: Override::CheckedNotAffected,
                hus_memorial: Override::CheckedNotAffected,
            },
        )
        .unwrap();
        for (x, y) in [(7.4, 8.), (4., 8.), (14., 10.29), (17., 24.29)] {
            assert_eq!(p.foot_surface(x, y, 0, true).unwrap(), Footing::Hard);
        }
        for (x, y) in [(14., 10.31), (17., 24.31), (7.4, 16.)] {
            assert_eq!(p.foot_surface(x, y, 0, true).unwrap(), Footing::Grass);
        }
    }
}
