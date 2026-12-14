//! Source christmasLights.ts. Tile-local placement, using the same outside
//! rings as tram spans and the tile's own (edge-clamped) hAt at both ends.
//! One small instance per wire segment. The first carries no bulb.
use crate::{
    native_wires::Error,
    roads::Street,
    tram_wires::{Point, PreparedWires, Source, hypot},
};
const SPACING: f64 = 14.;
const REACH: f64 = 16.;
fn festive(name: &str) -> bool {
    matches!(
        name,
        "Na Příkopě"
            | "Václavské náměstí"
            | "28. října"
            | "Národní"
            | "Na Můstku"
            | "Pařížská"
            | "Karlova"
            | "Celetná"
            | "Železná"
            | "Melantrichova"
            | "Rytířská"
            | "Havelská"
            | "Jilská"
            | "Michalská"
            | "Dlouhá"
            | "Nerudova"
            | "Mostecká"
            | "Vodičkova"
            | "Jindřišská"
            | "Na Poříčí"
            | "Jungmannova"
            | "Spálená"
            | "Na Perštýně"
            | "Kaprova"
            | "Malé náměstí"
    )
}

fn cast(rings: &[Vec<Point>], [x, y]: Point, [dx, dy]: Point) -> f64 {
    let mut best = f64::INFINITY;
    for ring in rings {
        for pair in ring.windows(2) {
            let [ax, ay] = pair[0];
            let ex = pair[1][0] - ax;
            let ey = pair[1][1] - ay;
            let den = dx * ey - dy * ex;
            if den.abs() < 1e-9 {
                continue;
            }
            let qx = ax - x;
            let qy = ay - y;
            let t = (qx * ey - qy * ex) / den;
            let u = (qx * dy - qy * dx) / den;
            if t > 0.5 && t < REACH && t < best && (0.0..=1.0).contains(&u) {
                best = t;
            }
        }
    }
    best
}
struct Span {
    centre: Point,
    start: [f64; 3],
    end: [f64; 3],
    n: usize,
}
impl Span {
    fn at(&self, k: usize) -> [f32; 3] {
        let t = k as f64 / self.n as f64;
        let lerp = |axis: usize| self.start[axis] + (self.end[axis] - self.start[axis]) * t;
        [
            lerp(0) as f32,
            (lerp(2) - 0.7 * 4. * t * (1. - t)) as f32,
            -lerp(1) as f32,
        ]
    }
}

pub(crate) fn prepare<'a>(
    source: &Source,
    streets: impl Iterator<Item = &'a Street>,
    ground: impl Fn(f64, f64) -> f64,
    cancelled: impl Fn() -> bool,
    work: &mut u64,
    available: usize,
    geometry: &mut PreparedWires,
) -> Result<usize, Error> {
    let [west, south, east, north] = source.bounds;
    let mut spans: Vec<Span> = Vec::new();
    let mut count = 0usize;
    let mut wall_work = None;
    let mut charge = |n: u64| {
        *work = work.checked_add(n).ok_or(Error::Limit)?;
        if *work > crate::tile_grid::MAX_WORK as u64 {
            return Err(Error::Limit);
        }
        if cancelled() {
            return Err(Error::Cancelled);
        }
        Ok(())
    };
    for street in streets {
        if !street.name.as_deref().is_some_and(festive) {
            continue;
        }
        let walls = *wall_work.get_or_insert_with(|| {
            source
                .outlines
                .iter()
                .map(|r| r.len() as u64 + 1)
                .sum::<u64>()
        });
        let mut next = SPACING / 2.;
        let mut along = 0.;
        for pair in street.pts.windows(2) {
            let [ax, ay] = pair[0];
            let [bx, by] = pair[1];
            let len = hypot(bx - ax, by - ay);
            if !len.is_finite() || len > 1e6 {
                return Err(Error::Invalid("festive street length"));
            }
            if len < 1e-6 {
                continue;
            }
            let dx = (bx - ax) / len;
            let dy = (by - ay) / len;
            let nx = -dy;
            let ny = dx;
            while next <= along + len {
                charge(1 + spans.len() as u64)?;
                let f = next - along;
                next += SPACING;
                let x = ax + dx * f;
                let y = ay + dy * f;
                if x < west
                    || x >= east
                    || y < south
                    || y >= north
                    || spans
                        .iter()
                        .any(|s| hypot(s.centre[0] - x, s.centre[1] - y) < SPACING * 0.6)
                {
                    continue;
                }
                charge(2 * walls)?;
                let a = cast(&source.outlines, [x, y], [nx, ny]);
                let b = cast(&source.outlines, [x, y], [-nx, -ny]);
                if !(5.0..=30.0).contains(&(a + b)) {
                    continue;
                }
                let n = (((a + b) / 0.45).round() as usize).max(2);
                charge(n as u64 + 2)?;
                count = count.checked_add(n).ok_or(Error::Limit)?;
                let bytes = (spans.len() + 1) * std::mem::size_of::<Span>() + count * 28;
                if bytes > available {
                    return Err(Error::Limit);
                }
                let endpoint = |d: f64| {
                    let px = x + nx * d;
                    let py = y + ny * d;
                    [px, py, ground(px, py) + 6.2]
                };
                let start = endpoint(a - 0.05);
                let end = endpoint(-(b - 0.05));
                if !start.into_iter().chain(end).all(|v| (v as f32).is_finite()) {
                    return Err(Error::Invalid("festive ground"));
                }
                spans.try_reserve_exact(1).map_err(|_| Error::Limit)?;
                spans.push(Span {
                    centre: [x, y],
                    start,
                    end,
                    n,
                });
            }
            along += len;
        }
    }
    let scratch = spans.capacity() * std::mem::size_of::<Span>();
    if scratch + count * 28 > available {
        return Err(Error::Limit);
    }
    geometry
        .garlands
        .try_reserve_exact(count)
        .map_err(|_| Error::Limit)?;
    for span in spans {
        if cancelled() {
            return Err(Error::Cancelled);
        }
        let mut a = span.at(0);
        for k in 0..span.n {
            let b = span.at(k + 1);
            for p in [a, b] {
                let bounds = geometry.bounds.get_or_insert([p, p]);
                for (axis, value) in p.into_iter().enumerate() {
                    bounds[0][axis] = bounds[0][axis].min(value - 0.14);
                    bounds[1][axis] = bounds[1][axis].max(value + 0.05);
                }
            }
            geometry.garlands.push([
                a[0],
                a[1],
                a[2],
                b[0],
                b[1],
                b[2],
                if k == 0 { 0. } else { 1. },
            ]);
            a = b;
        }
    }
    Ok(scratch)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scene() -> (Source, Street) {
        let source = Source {
            bounds: [0., -10., 35., 10.],
            tram: vec![],
            deck_rails: None,
            roads: vec![],
            outlines: vec![vec![[0., -5.], [40., -5.], [40., 5.], [0., 5.], [0., -5.]]],
        };
        let street =
            serde_json::from_str(r#"{"name":"Karlova","pts":[[0,0],[1,0],[1,0],[40,0]]}"#).unwrap();
        (source, street)
    }
    #[test]
    fn source_split_street_duplicate_and_east_edge() {
        let (source, line) = scene();
        let mut g = PreparedWires::default();
        prepare(
            &source,
            [&line, &line].into_iter(),
            |_, y| 100. + y / 10.,
            || false,
            &mut 0,
            8192,
            &mut g,
        )
        .unwrap();
        // Node Source christmasLights (real Three buffers), evaluated on this street.
        let first = g.garlands[0];
        assert_eq!(g.garlands.len() * 6, 264);
        assert_eq!(g.garlands.iter().filter(|v| v[6] == 1.).count() * 24, 1008);
        assert_eq!(first, [7., 106.695, -4.95, 7., 106.52851, -4.5, 0.]);
        assert_eq!(g.garlands[11][1], 105.5);
        assert_eq!(g.garlands[22][0], 21.);
        assert_eq!(g.gpu_bytes(), 44 * 28);
        assert!(!g.is_empty());
    }
    #[test]
    fn refused_before_output_and_unbridged_gaps_stay_empty() {
        let (mut source, mut line) = scene();
        let mut g = PreparedWires::default();
        let mut run = |s: &Source, l: &Street, bytes, stop| {
            prepare(
                s,
                [l].into_iter(),
                |_, _| 0.,
                || stop,
                &mut 0,
                bytes,
                &mut g,
            )
        };
        assert_eq!(run(&source, &line, 1, false), Err(Error::Limit));
        assert_eq!(run(&source, &line, 8192, true), Err(Error::Cancelled));
        line.name = Some("Karlov".to_owned());
        assert_eq!(run(&source, &line, 8192, false), Ok(0));
        line.name = Some("Národní".to_owned());
        source.outlines[0].truncate(2);
        assert_eq!(run(&source, &line, 8192, false), Ok(0));
        assert!(g.is_empty());
    }
}
